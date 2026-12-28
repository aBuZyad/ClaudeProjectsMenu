#requires -Version 5.1
<#
.SYNOPSIS
    Build the one-file installer around a signed package and its certificate.
    Result: dist\ClaudeProjectsMenu-vX.Y.Z-Setup.exe
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$Certificate
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'version.ps1')
$setupExe = Join-Path $root "dist\ClaudeProjectsMenu-v$(Get-ProjectVersion -Root $root)-Setup.exe"
$cargo = (Get-Command cargo.exe -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }

$env:CPM_MSIX = (Resolve-Path -LiteralPath $Package).Path
$env:CPM_CER  = (Resolve-Path -LiteralPath $Certificate).Path
try {
    $savedEAP = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'   # cargo reports progress on stderr
    & $cargo build --locked --release --manifest-path (Join-Path $root 'Cargo.toml') -p setup
    $exit = $LASTEXITCODE
} finally {
    $ErrorActionPreference = $savedEAP
    Remove-Item Env:CPM_MSIX, Env:CPM_CER
}
if ($exit -ne 0) { throw "cargo build (setup) failed with exit $exit." }
New-Item -ItemType Directory -Path (Split-Path $setupExe) -Force | Out-Null
Copy-Item (Join-Path $root 'target\release\ClaudeProjectsMenu-Setup.exe') $setupExe -Force
Write-Host "Installer ready: $setupExe" -ForegroundColor Green
