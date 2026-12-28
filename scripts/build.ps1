#requires -Version 5.0
<#
.SYNOPSIS
    Builds, packages, and signs the ClaudeProjectsMenu MSIX.

.DESCRIPTION
    Performs these steps in order:
      1. `cargo build --release -p claude_projects_menu` → native DLL.
      2. `cargo build --release -p settings-ui`         → Settings UI EXE.
      3. `cargo build --release -p launcher`            → launcher EXE
         (unpackaged helper; see launcher/src/main.rs for why).
      4. Regenerates asset PNGs if missing.
      5. Stages: DLL + EXEs + AppxManifest + Assets into a scratch folder.
      6. `makeappx pack`                                → MSIX.
      7. `signtool sign` with the key from signing.ps1  → signed MSIX.

.PARAMETER SkipSigning
    Produce an unsigned MSIX. The package cannot be installed without signing,
    but this is useful for smoke-testing the manifest + packing.

.EXAMPLE
    .\build.ps1
    .\build.ps1 -SkipSigning
#>

[CmdletBinding()]
param(
    [switch]$SkipSigning
)

$ErrorActionPreference = 'Stop'

# --- Paths -------------------------------------------------------------------

$root       = Resolve-Path (Join-Path $PSScriptRoot '..')
$scripts    = $PSScriptRoot
$cargoTgt   = Join-Path $root 'target\release'
# Workspace members share the root target dir, so the Settings EXE lives in $cargoTgt too.
$uiTgt      = $cargoTgt
$pkgSrc     = Join-Path $root 'package'
$assetsSrc  = Join-Path $pkgSrc 'Assets'
$manifest   = Join-Path $pkgSrc 'AppxManifest.xml'
$binOut     = Join-Path $root 'bin'
$staging    = Join-Path $binOut 'staging'
. (Join-Path $scripts 'version.ps1')
$version    = Get-ProjectVersion -Root $root
$msixPath   = Join-Path $binOut "ClaudeProjectsMenu-v$version.msix"
. (Join-Path $scripts 'signing.ps1')

# --- Tool discovery ----------------------------------------------------------

. (Join-Path $scripts 'sdk.ps1')

function Resolve-Cargo {
    $c = Get-Command cargo.exe -ErrorAction SilentlyContinue
    if ($c) { return $c.Source }
    $u = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (Test-Path $u) { return $u }
    throw "cargo.exe not found. Install Rust from https://rustup.rs/"
}

$cargo    = Resolve-Cargo
$makeappx = Resolve-SdkTool 'makeappx.exe'
$makepri  = Resolve-SdkTool 'makepri.exe'
$signtool = Resolve-SdkTool 'signtool.exe'

Write-Host "Tools:" -ForegroundColor DarkGray
Write-Host "  cargo:    $cargo"
Write-Host "  makeappx: $makeappx"
Write-Host "  signtool: $signtool"

# --- Step 1: build the DLL --------------------------------------------------

Write-Host ""
Write-Host "[1/6] Building shell extension DLL (release)..." -ForegroundColor Cyan
# cargo writes progress to stderr; PS treats that as error records.
# Temporarily relax ErrorActionPreference around native-command calls.
$savedEAP = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    Push-Location $root
    & $cargo build --locked --release -p claude_projects_menu
    $exit = $LASTEXITCODE
    Pop-Location
    if ($exit -ne 0) { throw "cargo build (DLL) failed with exit $exit." }
}
finally { $ErrorActionPreference = $savedEAP }

$dllSrc = Join-Path $cargoTgt 'claude_projects_menu.dll'
if (-not (Test-Path $dllSrc)) { throw "DLL not found at $dllSrc." }

# --- Step 2: build the Settings UI EXE ---------------------------------------

Write-Host ""
Write-Host "[2/6] Building Settings UI executable..." -ForegroundColor Cyan
$savedEAP = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    Push-Location $root
    & $cargo build --locked --release -p settings-ui
    $exit = $LASTEXITCODE
    Pop-Location
    if ($exit -ne 0) { throw "cargo build (settings-ui) failed with exit $exit." }
}
finally { $ErrorActionPreference = $savedEAP }

$uiExe = Join-Path $uiTgt 'claude-projects-menu-settings.exe'
if (-not (Test-Path $uiExe)) { throw "Settings UI EXE not found at $uiExe." }

# --- Step 3: build the launcher EXE -----------------------------------------
# The launcher is spawned by the shell-extension DLL with
# PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY = BREAKAWAY_ENABLE_PROCESS_TREE so it
# runs without package identity and its WT-fragment writes reach the real
# %LOCALAPPDATA% path (MSIX otherwise redirects those writes into LocalCache).

Write-Host ""
Write-Host "[3/6] Building launcher helper executable..." -ForegroundColor Cyan
$savedEAP = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    Push-Location $root
    & $cargo build --locked --release -p launcher
    $exit = $LASTEXITCODE
    Pop-Location
    if ($exit -ne 0) { throw "cargo build (launcher) failed with exit $exit." }
}
finally { $ErrorActionPreference = $savedEAP }

$launcherExe = Join-Path $cargoTgt 'claude-projects-menu-launcher.exe'
if (-not (Test-Path $launcherExe)) { throw "Launcher EXE not found at $launcherExe." }

# --- Step 4: ensure assets exist --------------------------------------------

Write-Host ""
Write-Host "[4/6] Ensuring MSIX assets + runtime icons exist..." -ForegroundColor Cyan
# MSIX store assets (PNG logos required by the manifest).
if (-not (Test-Path (Join-Path $assetsSrc 'Square44x44Logo.png'))) {
    & (Join-Path $scripts 'gen-assets.ps1') -OutDir $assetsSrc
}
# Runtime icons (.ico files the shell extension references at runtime).
if (-not (Test-Path (Join-Path $root 'icons\claude-main.ico'))) {
    & (Join-Path $scripts 'gen-icons.ps1') -Root $root
}

# --- Step 5: stage the package ----------------------------------------------

Write-Host ""
Write-Host "[5/6] Staging package..." -ForegroundColor Cyan
if (Test-Path $staging) { Remove-Item $staging -Recurse -Force }
New-Item -ItemType Directory -Path $staging -Force | Out-Null

Copy-Item $dllSrc      (Join-Path $staging 'claude_projects_menu.dll')          -Force
Copy-Item $uiExe       (Join-Path $staging 'claude-projects-menu-settings.exe') -Force
Copy-Item $launcherExe (Join-Path $staging 'claude-projects-menu-launcher.exe') -Force
# The version is written in one place, Cargo.toml.
$placeholder  = 'Version="0.0.0.0"'
$manifestText = [IO.File]::ReadAllText($manifest)
if (($manifestText -split [regex]::Escape($placeholder)).Count -ne 2) { throw "AppxManifest.xml must contain $placeholder exactly once." }
[IO.File]::WriteAllText((Join-Path $staging 'AppxManifest.xml'), $manifestText.Replace($placeholder, "Version=`"$version.0`""))
Copy-Item $assetsSrc   (Join-Path $staging 'Assets') -Recurse -Force

# Ship config.json + icons/ alongside so the DLL finds them next to itself.
Copy-Item (Join-Path $root 'config.json') (Join-Path $staging 'config.json') -Force -ErrorAction SilentlyContinue
if (Test-Path (Join-Path $root 'icons')) {
    Copy-Item (Join-Path $root 'icons') (Join-Path $staging 'icons') -Recurse -Force
}

# The index of the logo's sizes; without it Windows only knows the file named in the manifest.
$priConfig = Join-Path $binOut 'priconfig.xml'
New-Item -ItemType Directory -Path $binOut -Force | Out-Null
& $makepri createconfig /cf $priConfig /dq en-US /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri createconfig failed with exit $LASTEXITCODE." }
# Everything goes into one index: this package has no separate resource packages.
$xml = [xml](Get-Content -LiteralPath $priConfig -Raw)
$xml.SelectNodes('/resources/packaging') | ForEach-Object { [void]$_.ParentNode.RemoveChild($_) }
$xml.Save($priConfig)
& $makepri new /pr $staging /cf $priConfig /mn (Join-Path $staging 'AppxManifest.xml') /of (Join-Path $staging 'resources.pri') /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri new failed with exit $LASTEXITCODE." }
Remove-Item -LiteralPath $priConfig

Write-Host "Staging contents:" -ForegroundColor DarkGray
Get-ChildItem $staging -Recurse -File | ForEach-Object {
    Write-Host ("  {0,-50} {1,8} bytes" -f $_.FullName.Substring($staging.Length + 1), $_.Length)
}

# --- Step 6: pack + sign -----------------------------------------------------

Write-Host ""
Write-Host "[6/6] Packing MSIX..." -ForegroundColor Cyan
if (-not (Test-Path $binOut)) { New-Item -ItemType Directory -Path $binOut -Force | Out-Null }
if (Test-Path $msixPath) { Remove-Item $msixPath -Force }

$savedEAP = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    & $makeappx pack /d $staging /p $msixPath /o
    $exit = $LASTEXITCODE
} finally { $ErrorActionPreference = $savedEAP }
if ($exit -ne 0) { throw "makeappx pack failed with exit $exit." }

Write-Host "MSIX created: $msixPath" -ForegroundColor Green

if ($SkipSigning) {
    Write-Host ""
    Write-Host 'Skipping signing (SkipSigning flag). MSIX is NOT installable until signed.' -ForegroundColor Yellow
    exit 0
}

$cert = Get-SigningCert
if (-not $cert) {
    throw "No signing key in this Windows account. Run .\install.ps1 -GenerateCertOnly first."
}

Write-Host ""
Write-Host "Signing MSIX with $($cert.Thumbprint)..." -ForegroundColor Cyan
Invoke-PackageSigning -Package $msixPath -Thumbprint $cert.Thumbprint -SignTool $signtool

Write-Host ""
Write-Host "Signed MSIX ready at: $msixPath" -ForegroundColor Green
