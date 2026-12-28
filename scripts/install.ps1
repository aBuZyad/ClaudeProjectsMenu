#requires -Version 7.0
<#
.SYNOPSIS
    First-time install of ClaudeProjectsMenu.

.DESCRIPTION
    Performs the ONE-TIME setup needed to install a self-signed MSIX:
      1. Creates the signing key in this Windows account (skipped if it exists).
      2. Imports the cert's public half into Cert:\LocalMachine\TrustedPeople, so
         Windows accepts the signed MSIX (needs admin once), and withdraws trust
         from retired keys.
      3. Builds the MSIX via build.ps1 (includes signing).
      4. (Optional) Patches the user's Windows Terminal settings.json so tab
         titles no longer get overwritten by the shell / Claude Code.
      5. Installs the package via Add-AppxPackage.

    After this, subsequent updates just re-run build.ps1 (same cert, same trust)
    and the user can Add-AppxPackage without repeating steps 1-2.

.PARAMETER GenerateCertOnly
    Only do steps 1-2 (cert + trust) and exit. Useful for first-run preparation
    before a full build.

.PARAMETER SkipWTSettings
    Don't modify the user's Windows Terminal settings.json.

.PARAMETER Force
    Reinstall even if the package is already installed. The user's settings are
    saved before the old package is removed and restored afterwards.

.EXAMPLE
    .\install.ps1
    .\install.ps1 -GenerateCertOnly
    .\install.ps1 -SkipWTSettings
#>

[CmdletBinding()]
param(
    [switch]$GenerateCertOnly,
    [switch]$SkipWTSettings,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'

# Load the PKI module and make sure the Cert: PSDrive exists. Both are normally
# auto-loaded, but some session configurations (especially under `-NoProfile`
# or customized profiles) skip them. We defensively import/register.
try { Import-Module PKI -ErrorAction SilentlyContinue -WarningAction SilentlyContinue } catch {}
if (-not (Get-PSDrive -Name Cert -ErrorAction SilentlyContinue)) {
    try {
        New-PSDrive -Name Cert -PSProvider Certificate -Root '' -Scope Script -ErrorAction Stop | Out-Null
    } catch {
        # Fallback: load the Certificate provider via its module.
        try { Import-Module Microsoft.PowerShell.Security -ErrorAction SilentlyContinue -WarningAction SilentlyContinue -DisableNameChecking } catch {}
    }
}

# --- Paths -------------------------------------------------------------------

$root        = Resolve-Path (Join-Path $PSScriptRoot '..')
$certDir     = Join-Path $root '.cert'
$cerPath     = Join-Path $certDir 'ClaudeProjectsMenu.cer'
. (Join-Path $PSScriptRoot 'version.ps1')
$msixPath    = Join-Path $root "bin\ClaudeProjectsMenu-v$(Get-ProjectVersion -Root $root).msix"

# Settings UI config, at the path MSIX redirects it to (see user-config.ps1).
$userConfig = @{
    LivePath    = Join-Path $env:LOCALAPPDATA 'Packages\Buzyacode.ClaudeProjectsMenu_ek4g4dmkdew3e\LocalCache\Local\Buzyacode\ClaudeProjectsMenu\config.json'
    PendingPath = Join-Path $root 'bin\user-config.pending.json'
}
$userConfigLast = Join-Path $root 'bin\user-config.last.json'
. (Join-Path $PSScriptRoot 'user-config.ps1')

. (Join-Path $PSScriptRoot 'signing.ps1')

# --- Step 1: generate certificate if missing ---------------------------------

function Ensure-Cert {
    $script:cert = Get-SigningCert
    if ($cert) {
        Write-Host '[1/5] Signing key already exists - skipping.' -ForegroundColor DarkGray
    } else {
        Write-Host '[1/5] Creating the signing key...' -ForegroundColor Cyan
        $script:cert = New-SigningCert
        Write-Host "      Thumbprint: $($cert.Thumbprint)" -ForegroundColor DarkGray
    }
    if (-not (Test-Path $certDir)) { New-Item -ItemType Directory -Path $certDir -Force | Out-Null }
    Export-Certificate -Cert $cert -FilePath $cerPath | Out-Null   # public half only
}

# --- Step 2: trust the cert ---------------------------------------------------

function Test-IsAdmin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    ([Security.Principal.WindowsPrincipal]$id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Ensure-Trust {
    # MSIX deployment reads the machine's stores, not the user's. TrustedPeople is
    # enough and is what Microsoft recommends; the Root store would also make Windows
    # trust anything this certificate vouches for.
    $trusted = Test-Path "Cert:\LocalMachine\TrustedPeople\$($cert.Thumbprint)"
    $retired = foreach ($store in 'TrustedPeople', 'Root') {
        foreach ($t in $RetiredThumbprints) {
            $path = "Cert:\LocalMachine\$store\$t"
            if (Test-Path $path) { $path }
        }
    }
    if ((-not $trusted -or $retired) -and -not (Test-IsAdmin)) {
        throw @"
Changing which certificates this computer trusts requires administrator privileges.
Please run this script from an elevated PowerShell (Run as Administrator), ONE TIME ONLY.
After that, rebuilds and reinstalls work without admin.
"@
    }
    if ($trusted) {
        Write-Host '[2/5] Certificate already trusted - skipping.' -ForegroundColor DarkGray
    } else {
        Write-Host '[2/5] Trusting the certificate (LocalMachine\TrustedPeople)...' -ForegroundColor Cyan
        Import-Certificate -FilePath $cerPath -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
    }
    $script:retiredTrust = $retired
}

# Runs after the new package is installed: the old one is signed with the retired key.
function Remove-RetiredTrust {
    foreach ($path in $retiredTrust) {
        Remove-Item -LiteralPath $path
        Write-Host "      No longer trusted: $path" -ForegroundColor DarkGray
    }
}

# --- Step 3: build + sign MSIX -----------------------------------------------

function Invoke-Build {
    Write-Host '[3/5] Building signed MSIX...' -ForegroundColor Cyan
    & (Join-Path $PSScriptRoot 'build.ps1')
    if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne $null) { throw "build.ps1 failed." }
    if (-not (Test-Path $msixPath)) { throw "MSIX not produced at $msixPath" }
}

# --- Step 4: patch Windows Terminal settings.json ----------------------------
#
# Historical note: earlier revisions set `suppressApplicationTitle = true` to
# lock the tab title. That backfired — WT then uses `profile.name` whenever the
# shell touches the title, so tabs flipped to "Claude Projects" after the first
# keystroke. We now rely on PowerShell prompt injection (see terminal.rs) to
# reset the title after every command, and we actively STRIP any
# suppressApplicationTitle entries left behind by previous installs.

function Patch-WTSettings {
    if ($SkipWTSettings) {
        Write-Host '[4/5] Skipping Windows Terminal settings patch (flag).' -ForegroundColor DarkGray
        return
    }

    $wtPath = Join-Path $env:LOCALAPPDATA 'Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json'
    if (-not (Test-Path $wtPath)) {
        Write-Host '[4/5] Windows Terminal settings.json not found - skipping.' -ForegroundColor DarkGray
        return
    }

    Write-Host '[4/5] Checking Windows Terminal settings...' -ForegroundColor Cyan
    $text = Get-Content $wtPath -Raw -Encoding UTF8
    $json = $text | ConvertFrom-Json
    $before = $json | ConvertTo-Json -Depth 20

    if (-not $json.profiles) {
        $json | Add-Member -NotePropertyName 'profiles' -NotePropertyValue (New-Object PSObject) -Force
    }
    if (-not $json.profiles.defaults) {
        $json.profiles | Add-Member -NotePropertyName 'defaults' -NotePropertyValue (New-Object PSObject) -Force
    }

    # STRIP suppressApplicationTitle from defaults - letting it through causes
    # WT to lock the tab title to profile.name on any app-side title update.
    if ($json.profiles.defaults.PSObject.Properties.Name -contains 'suppressApplicationTitle') {
        $json.profiles.defaults.PSObject.Properties.Remove('suppressApplicationTitle')
        Write-Host '      Removed profiles.defaults.suppressApplicationTitle (legacy)' -ForegroundColor DarkGray
    }

    # Also strip it from every individual profile for the same reason.
    if ($json.profiles.list) {
        foreach ($p in $json.profiles.list) {
            if ($p.PSObject.Properties.Name -contains 'suppressApplicationTitle') {
                $p.PSObject.Properties.Remove('suppressApplicationTitle')
            }
        }
    }

    # Detect user's preferred PowerShell edition. If both are available we
    # prefer pwsh (PS 7+) because its $PROFILE usually holds the user's
    # custom aliases and modules — hard-coding powershell.exe was skipping them.
    $shellCmd = 'powershell.exe'
    if (Get-Command pwsh.exe -ErrorAction SilentlyContinue) { $shellCmd = 'pwsh.exe' }
    Write-Host "      Detected shell for profile commandline: $shellCmd" -ForegroundColor DarkGray

    # Dedicated "Claude Projects" profile. Its ONLY purpose now is to force
    # `elevate = false` (not overridable via wt.exe flags), which prevents
    # UAC prompts when the user's default profile has elevate=true. Our
    # shell extension OVERRIDES the commandline with its own invocation
    # (shell + -File init.ps1) so the title survives user commands.
    $claudeProfileGuid = '{8a6e4cab-cba9-4f12-8317-ee7f2f3a5d91}'
    if (-not $json.profiles.list) {
        $json.profiles | Add-Member -NotePropertyName 'list' -NotePropertyValue @() -Force
    }
    $existing = @($json.profiles.list) | Where-Object { $_.guid -eq $claudeProfileGuid } | Select-Object -First 1
    if ($existing) {
        $existing | Add-Member -NotePropertyName 'elevate'     -NotePropertyValue $false     -Force
        $existing | Add-Member -NotePropertyName 'commandline' -NotePropertyValue $shellCmd  -Force
        $existing | Add-Member -NotePropertyName 'hidden'      -NotePropertyValue $true      -Force
    } else {
        $claudeProfile = [pscustomobject]@{
            guid        = $claudeProfileGuid
            name        = 'Claude Projects'
            commandline = $shellCmd
            elevate     = $false
            hidden      = $true
        }
        $json.profiles.list = @($json.profiles.list) + @($claudeProfile)
        Write-Host '      Added dedicated "Claude Projects" profile' -ForegroundColor DarkGray
    }

    # Merge new tabs into the existing WT window when one is open.
    $json | Add-Member -NotePropertyName 'windowingBehavior' -NotePropertyValue 'useAnyExisting' -Force

    $after = $json | ConvertTo-Json -Depth 20
    if ($after -ceq $before) {
        Write-Host '      Already as needed - file not touched.' -ForegroundColor DarkGray
        return
    }
    $backup = $wtPath + ('.bak-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    Copy-Item $wtPath $backup
    # Write beside it, then swap: Terminal never sees half a file.
    [IO.File]::WriteAllText("$wtPath.tmp", $after)
    Move-Item -LiteralPath "$wtPath.tmp" -Destination $wtPath -Force
    Write-Host "      Updated (backup at $backup)." -ForegroundColor DarkGray
}

# --- Step 5: install MSIX ----------------------------------------------------

function Install-Package {
    $existing = Get-AppxPackage -Name 'Buzyacode.ClaudeProjectsMenu' -ErrorAction SilentlyContinue
    if ($existing -and -not $Force) {
        Write-Host "[5/5] Already installed ($($existing.PackageFullName))." -ForegroundColor DarkGray
        Write-Host "      Run with -Force to reinstall." -ForegroundColor DarkGray
        Restore-UserConfig @userConfig -LastPath $userConfigLast   # left by an interrupted run
        return
    }
    if ($existing -and $Force) {
        Write-Host "[5/5] Removing existing package..." -ForegroundColor Cyan
        Backup-UserConfig @userConfig
        Remove-AppxPackage -Package $existing.PackageFullName
    }

    Write-Host "[5/5] Installing MSIX..." -ForegroundColor Cyan
    Add-AppxPackage -Path $msixPath -ForceUpdateFromAnyVersion
    Restore-UserConfig @userConfig -LastPath $userConfigLast
    Write-Host "      Installed." -ForegroundColor Green
}

# --- Orchestrate -------------------------------------------------------------

Ensure-Cert
Ensure-Trust

if ($GenerateCertOnly) {
    Write-Host ''
    Write-Host 'Cert generation + trust complete. Run build.ps1 to package, then re-run install.ps1.' -ForegroundColor Green
    exit 0
}

Invoke-Build
Patch-WTSettings
Install-Package
Remove-RetiredTrust

Write-Host ''
Write-Host 'Claude Projects Menu installed.' -ForegroundColor Green
Write-Host 'Right-click on any folder (or inside a folder) to open the menu.' -ForegroundColor Green
