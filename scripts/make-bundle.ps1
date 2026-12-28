#requires -Version 5.1
<#
.SYNOPSIS
    Assemble a redistributable ZIP for end users.

.DESCRIPTION
    Takes:
      - bin/ClaudeProjectsMenu-vX.Y.Z.msix    (signed MSIX from build.ps1)
      - .cert/ClaudeProjectsMenu.cer          (PUBLIC certificate — NOT the .pfx!)
      - dist-template/install.ps1
      - dist-template/uninstall.ps1
      - dist-template/README.html
      - dist-template/README.md

    Produces:
      - dist/ClaudeProjectsMenu-vX.Y.Z-redistributable/   (staging folder)
      - dist/ClaudeProjectsMenu-vX.Y.Z-redistributable.zip (the shippable artifact)

    Runs every test first. Refuses to include private keys, a package signed with
    another key, or one without a time stamp.

.PARAMETER Version
    Package version to bundle. Defaults to the version in Cargo.toml.

.EXAMPLE
    .\scripts\make-bundle.ps1
    .\scripts\make-bundle.ps1 -Version 1.2.0
#>

[CmdletBinding()]
param(
    [string]$Version
)

$ErrorActionPreference = 'Stop'

# --- Paths -------------------------------------------------------------------

$root          = Resolve-Path (Join-Path $PSScriptRoot '..')
if (-not $Version) {
    . (Join-Path $PSScriptRoot 'version.ps1')
    $Version = Get-ProjectVersion -Root $root
}
$templateDir   = Join-Path $root 'dist-template'
$distDir       = Join-Path $root 'dist'
$msixSrc       = Join-Path $root "bin\ClaudeProjectsMenu-v$Version.msix"
$cerSrc        = Join-Path $root '.cert\ClaudeProjectsMenu.cer'

$bundleName    = "ClaudeProjectsMenu-v$Version-redistributable"
$bundleStage   = Join-Path $distDir $bundleName
$bundleZip     = Join-Path $distDir "$bundleName.zip"

# --- Preconditions -----------------------------------------------------------

Write-Host ''
Write-Host '=== ClaudeProjectsMenu bundle builder ===' -ForegroundColor Cyan
Write-Host ''

& (Join-Path $PSScriptRoot 'test.ps1')

if (-not (Test-Path $msixSrc)) {
    throw "MSIX not found at $msixSrc. Run scripts\build.ps1 first."
}
if (-not (Test-Path $cerSrc)) {
    throw "Public certificate not found at $cerSrc. Run scripts\install.ps1 -GenerateCertOnly first."
}
if (-not (Test-Path $templateDir)) {
    throw "Template folder not found at $templateDir."
}

# --- Safety: refuse to include the PFX ---------------------------------------

$forbidden = @('*.pfx', '*.key', '*.pvk')
$candidates = Get-ChildItem -Path $templateDir -Recurse -File -Include $forbidden -ErrorAction SilentlyContinue
if ($candidates) {
    throw "Forbidden file(s) detected in template: $($candidates.FullName -join ', '). Refusing to bundle."
}

# Sanity: make sure the cer is public only (no private key marker).
# X509Certificate2::HasPrivateKey == false for a pure .cer file.
try {
    $certObj = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 $cerSrc
    if ($certObj.HasPrivateKey) {
        throw "$cerSrc unexpectedly contains a private key. Refusing to bundle."
    }
} finally {
    if ($certObj) { $certObj.Dispose() }
}

# Recipients trust this .cer, so the package must be signed with exactly that key, and
# time stamped so that it still installs after the certificate expires.
$sig = Get-AuthenticodeSignature -LiteralPath $msixSrc
$cerThumb = (New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 $cerSrc).Thumbprint
if ($sig.SignerCertificate.Thumbprint -ne $cerThumb) { throw "$msixSrc is not signed with the key of $cerSrc. Run scripts\build.ps1." }
if (-not $sig.TimeStamperCertificate) { throw "$msixSrc has no time stamp. Run scripts\build.ps1 while online." }

# --- One-file installer: the package and its certificate inside one program ----

$setupExe = Join-Path $distDir "ClaudeProjectsMenu-v$Version-Setup.exe"
& (Join-Path $PSScriptRoot 'build-setup.ps1') -Package $msixSrc -Certificate $cerSrc

# --- Clean + stage -----------------------------------------------------------

Write-Host "Staging bundle in: $bundleStage" -ForegroundColor Cyan

if (Test-Path $bundleStage) { Remove-Item $bundleStage -Recurse -Force }
if (Test-Path $bundleZip)   { Remove-Item $bundleZip   -Force }
New-Item -ItemType Directory -Path $bundleStage -Force | Out-Null
if (-not (Test-Path $distDir)) { New-Item -ItemType Directory -Path $distDir -Force | Out-Null }

# Copy the signed MSIX
Copy-Item $msixSrc (Join-Path $bundleStage (Split-Path $msixSrc -Leaf)) -Force

# Copy the PUBLIC certificate only
Copy-Item $cerSrc (Join-Path $bundleStage 'ClaudeProjectsMenu.cer') -Force

# Copy template scripts + docs
Copy-Item (Join-Path $templateDir 'install.ps1')   (Join-Path $bundleStage 'install.ps1')   -Force
Copy-Item (Join-Path $templateDir 'uninstall.ps1') (Join-Path $bundleStage 'uninstall.ps1') -Force
Copy-Item (Join-Path $templateDir 'README.html')   (Join-Path $bundleStage 'README.html')   -Force
Copy-Item (Join-Path $templateDir 'README.md')     (Join-Path $bundleStage 'README.md')     -Force

# Fill in the version. The .ps1 files keep a UTF-8 BOM: without it Windows
# PowerShell 5.1 ("Run with PowerShell") misreads the Arabic text and refuses them.
$filesToRewrite = @('install.ps1', 'uninstall.ps1', 'README.html', 'README.md')
foreach ($f in $filesToRewrite) {
    $p = Join-Path $bundleStage $f
    if (Test-Path $p) {
        $new = [IO.File]::ReadAllText($p).Replace('{{VERSION}}', $Version).Replace('{{THUMBPRINT}}', $cerThumb)
        [IO.File]::WriteAllText($p, $new, [Text.UTF8Encoding]::new($f -like '*.ps1'))
    }
}

# Parse the scripts with Windows PowerShell 5.1, the engine recipients run them with.
foreach ($f in @('install.ps1', 'uninstall.ps1')) {
    $env:CPM_CHECK = Join-Path $bundleStage $f
    $errors = powershell.exe -NoProfile -NonInteractive -Command {
        $t = $null; $e = $null
        [void][System.Management.Automation.Language.Parser]::ParseFile($env:CPM_CHECK, [ref]$t, [ref]$e)
        $e.Count
    }
    Remove-Item Env:CPM_CHECK
    if ("$errors" -ne '0') { throw "$f does not parse in Windows PowerShell 5.1 ($errors errors)." }
}

# --- Show contents -----------------------------------------------------------

Write-Host ''
Write-Host 'Bundle contents:' -ForegroundColor Cyan
Get-ChildItem $bundleStage -File | ForEach-Object {
    $size = if ($_.Length -gt 1MB) {
        '{0:N2} MB' -f ($_.Length / 1MB)
    } elseif ($_.Length -gt 1KB) {
        '{0:N1} KB' -f ($_.Length / 1KB)
    } else {
        "$($_.Length) bytes"
    }
    Write-Host ("  {0,-45} {1,10}" -f $_.Name, $size)
}

# --- Zip ---------------------------------------------------------------------

Write-Host ''
Write-Host 'Creating ZIP...' -ForegroundColor Cyan
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $bundleStage, $bundleZip,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false  # don't include root folder — extract contents directly
)

$zipSize = (Get-Item $bundleZip).Length
$zipSizeStr = if ($zipSize -gt 1MB) { '{0:N2} MB' -f ($zipSize / 1MB) } else { '{0:N0} KB' -f ($zipSize / 1KB) }

Write-Host ''
Write-Host "  ✓ ZIP ready:  $bundleZip  ($zipSizeStr)" -ForegroundColor Green
Write-Host "  ✓ Folder:     $bundleStage" -ForegroundColor Green
Write-Host ''
Write-Host "Send this one file: $setupExe" -ForegroundColor DarkGray
Write-Host 'They double-click it. The ZIP is only for installing with scripts.' -ForegroundColor DarkGray
Write-Host ''
