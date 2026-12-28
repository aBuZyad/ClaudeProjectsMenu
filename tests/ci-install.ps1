#requires -Version 7.0
<#
.SYNOPSIS
    Install the tool with its real installer, look at the result, and remove it again.

.DESCRIPTION
    Only for GitHub's throwaway computers: removing the tool deletes its settings.

.PARAMETER ThrowawayKey
    First sign the package in bin with a new key and build the installer around it.
    Otherwise the installer in dist is used.
#>
[CmdletBinding()]
param([switch]$ThrowawayKey)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This would delete the settings of an installed copy. It runs on GitHub only.' }

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $root 'scripts\version.ps1')
$version = Get-ProjectVersion -Root $root
$setup = Join-Path $root "dist\ClaudeProjectsMenu-v$version-Setup.exe"
$temp = Join-Path $env:RUNNER_TEMP 'install-test'
New-Item -ItemType Directory -Path $temp -Force | Out-Null
function Get-Installed { Get-AppxPackage -Name 'Buzyacode.ClaudeProjectsMenu' }

function Invoke-Program([string]$Path, [string[]]$Arguments) {
    $p = Start-Process -FilePath $Path -ArgumentList $Arguments -PassThru
    if (-not $p.WaitForExit(180000)) { $p.Kill(); throw "$(Split-Path $Path -Leaf) $Arguments did not finish." }
    $p.ExitCode
}

if ($ThrowawayKey) {
    . (Join-Path $root 'scripts\signing.ps1')
    . (Join-Path $root 'scripts\sdk.ps1')
    $key = New-SigningCert
    $package = Join-Path $temp 'package.msix'
    Copy-Item (Join-Path $root "bin\ClaudeProjectsMenu-v$version.msix") $package
    Invoke-PackageSigning -Package $package -Thumbprint $key.Thumbprint -SignTool (Resolve-SdkTool 'signtool.exe')
    Export-Certificate -Cert $key -FilePath (Join-Path $temp 'package.cer') | Out-Null
    & (Join-Path $root 'scripts\build-setup.ps1') -Package $package -Certificate (Join-Path $temp 'package.cer')
}

$trustedBefore = (Get-ChildItem Cert:\LocalMachine\TrustedPeople).Count
$code = Invoke-Program $setup '--install'
if ($code -ne 0) { throw "Setup --install ended with code $code." }
$installed = Get-Installed
if ($installed.Version -ne "$version.0" -or $installed.Status -ne 'Ok') { throw "Not installed properly: $($installed | Out-String)" }
Write-Host "ok   installed $($installed.PackageFullName)"

foreach ($file in 'claude_projects_menu.dll', 'claude-projects-menu-settings.exe', 'icons\update.ico', 'icons\tools.ico', 'icons\projects.ico', 'resources.pri', 'config.json') {
    if (-not (Test-Path -LiteralPath (Join-Path $installed.InstallLocation $file))) { throw "The package lacks $file." }
}

# Windows starts nothing from WindowsApps by its path, so a copy is run.
$launcher = Join-Path $temp 'launcher.exe'
Copy-Item -LiteralPath (Join-Path $installed.InstallLocation 'claude-projects-menu-launcher.exe') $launcher
# 6 = no answer, e.g. while the project has no public release yet.
$code = Invoke-Program $launcher '--mode', 'check-update', '--data', $temp
if ($code -notin 0, 6) { throw "The update check ended with code $code." }
$state = Get-Content -LiteralPath (Join-Path $temp 'update.json') -Raw | ConvertFrom-Json
Write-Host "ok   update check: code $code, newest version '$($state.latest)'"

$code = Invoke-Program $setup '--remove'
if ($code -ne 0) { throw "Setup --remove ended with code $code." }
if (Get-Installed) { throw 'The package is still installed.' }
if ((Get-ChildItem Cert:\LocalMachine\TrustedPeople).Count -ne $trustedBefore) { throw 'The certificate is still trusted.' }
Write-Host 'ok   removed, and the certificate is no longer trusted'
