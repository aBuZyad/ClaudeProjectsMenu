#requires -Version 5.0
<#
.SYNOPSIS
    Removes Claude Projects Menu.

.DESCRIPTION
    Uninstalls the MSIX package. Optionally also removes the trusted certificate
    and restores Windows Terminal settings.

    Uninstalling from Windows Settings (Apps) is an equivalent alternative to
    running this script. This script is a convenience.

.PARAMETER RemoveCert
    Also stop trusting the certificate (needs admin) and delete the signing key.
    The key cannot be recovered: recipients must trust a new certificate afterwards.

.PARAMETER RestoreWTSettings
    Revert the Windows Terminal settings changes made by install.ps1
    (suppressApplicationTitle + windowingBehavior). Requires a backup file
    to exist next to settings.json.

.EXAMPLE
    .\uninstall.ps1
    .\uninstall.ps1 -RemoveCert -RestoreWTSettings
#>

[CmdletBinding()]
param(
    [switch]$RemoveCert,
    [switch]$RestoreWTSettings
)

$ErrorActionPreference = 'Continue'

$root     = Resolve-Path (Join-Path $PSScriptRoot '..')
$certDir  = Join-Path $root '.cert'
. (Join-Path $PSScriptRoot 'signing.ps1')

# --- Step 1: remove MSIX -----------------------------------------------------

Write-Host '[1/3] Removing MSIX package...' -ForegroundColor Cyan
$existing = Get-AppxPackage -Name 'Buzyacode.ClaudeProjectsMenu' -ErrorAction SilentlyContinue
if ($existing) {
    Remove-AppxPackage -Package $existing.PackageFullName -ErrorAction SilentlyContinue
    if ($?) {
        Write-Host '      Package removed.' -ForegroundColor Green
    } else {
        Write-Host '      Remove-AppxPackage failed; may need a shell restart.' -ForegroundColor Yellow
    }
} else {
    Write-Host '      Package not installed.' -ForegroundColor DarkGray
}

# --- Step 2: optionally remove cert ------------------------------------------

if ($RemoveCert) {
    Write-Host '[2/3] Removing signing certificate...' -ForegroundColor Cyan
    foreach ($store in @('Cert:\LocalMachine\TrustedPeople', 'Cert:\LocalMachine\Root', 'Cert:\CurrentUser\My')) {
        $certs = Get-ChildItem -Path $store | Where-Object { $_.Subject -eq $SigningSubject }
        foreach ($c in $certs) {
            # -DeleteKey: otherwise the private key would stay behind without its certificate.
            $keyArg = if ($c.HasPrivateKey) { @{ DeleteKey = $true } } else { @{} }
            try {
                Remove-Item -Path $c.PSPath @keyArg -ErrorAction Stop
                Write-Host "      Removed from ${store}: $($c.Thumbprint)" -ForegroundColor DarkGray
            } catch {
                Write-Host "      Not removed from ${store}: $_" -ForegroundColor Yellow
            }
        }
    }
    $cerPath = Join-Path $certDir 'ClaudeProjectsMenu.cer'
    if (Test-Path $cerPath) { Remove-Item $cerPath -Force }
} else {
    Write-Host '[2/3] Keeping certificate (use -RemoveCert to remove).' -ForegroundColor DarkGray
}

# --- Step 3: optionally restore WT settings ---------------------------------

if ($RestoreWTSettings) {
    $wtPath = Join-Path $env:LOCALAPPDATA 'Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json'
    $backups = Get-ChildItem -Path (Split-Path $wtPath -Parent) -Filter 'settings.json.bak-*' -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending
    if ($backups -and $backups.Count -gt 0) {
        Write-Host "[3/3] Restoring Windows Terminal settings from $($backups[0].Name)..." -ForegroundColor Cyan
        Copy-Item -LiteralPath $backups[0].FullName -Destination "$wtPath.tmp" -Force -ErrorAction Stop
        Move-Item -LiteralPath "$wtPath.tmp" -Destination $wtPath -Force -ErrorAction Stop
        Write-Host '      Restored.' -ForegroundColor Green
    } else {
        Write-Host '[3/3] No backup file found; WT settings unchanged.' -ForegroundColor Yellow
    }
} else {
    Write-Host '[3/3] Keeping WT settings (use -RestoreWTSettings to revert).' -ForegroundColor DarkGray
}

Write-Host ''
Write-Host 'Done.' -ForegroundColor Green
