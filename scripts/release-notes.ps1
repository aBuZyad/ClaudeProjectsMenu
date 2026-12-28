#requires -Version 7.0
<#
.SYNOPSIS
    Print the GitHub release notes of the current version, from its section in CHANGELOG.md.

.PARAMETER Setup
    The installer; its SHA-256 is added to the notes.
#>
[CmdletBinding()]
param([string]$Setup)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'version.ps1')
$version = Get-ProjectVersion -Root $root

$changelog = (Get-Content -LiteralPath (Join-Path $root 'CHANGELOG.md') -Raw) -replace "`r`n", "`n"
if ($changelog -notmatch "(?ms)^## \[$([regex]::Escape($version))\][^\n]*\n(.*?)(?=^## \[|\z)") {
    throw "CHANGELOG.md has no section for $version."
}
$changes = $Matches[1].Trim()

@"
**Install or update:** download ``ClaudeProjectsMenu-v$version-Setup.exe`` and double-click it.

If Windows says it protected your PC, choose *More info*, then *Run anyway*. It says so because the program is not signed with a paid certificate.

$changes
"@
if ($Setup) { "`nSHA-256 of the installer: ``$((Get-FileHash -LiteralPath $Setup -Algorithm SHA256).Hash)``" }
