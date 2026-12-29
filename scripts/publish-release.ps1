#requires -Version 7.0
<#
.SYNOPSIS
    Publish the current version. GitHub builds, signs and publishes it.

.DESCRIPTION
    Run it once the version is committed and pushed to main. It checks what can be checked
    here, then pushes the tag vX.Y.Z, which starts .github/workflows/release.yml.

.PARAMETER DryRun
    Run every check and show the notes, but publish nothing.
#>
[CmdletBinding()]
param([switch]$DryRun)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$owner = 'aBuZyad'
$repo  = "$owner/ClaudeProjectsMenu"

# Uses $args on purpose: with declared parameters PowerShell would take a tool's own
# switches, such as "-a", for them.
function Invoke-Tool {
    $exe, $rest = $args
    $out = & $exe @rest
    if ($LASTEXITCODE -ne 0) { throw "$exe $($rest[0..3] -join ' ') failed (exit $LASTEXITCODE)." }
    $out
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'version.ps1')
$tag = "v$(Get-ProjectVersion -Root $root)"

# Asked from GitHub, because the repository may be renamed.
$repo = Invoke-Tool gh repo view (Invoke-Tool git -C $root remote get-url origin) --json nameWithOwner -q .nameWithOwner
$login = Invoke-Tool gh api user -q .login
if ($login -ne $owner) { throw "GitHub account is '$login', expected '$owner'. Run: gh auth switch --user $owner" }

if (Invoke-Tool git -C $root status --porcelain) { throw 'There are uncommitted changes.' }
$head = Invoke-Tool git -C $root rev-parse HEAD
$remote = (Invoke-Tool git -C $root ls-remote origin refs/heads/main) -split '\s+' | Select-Object -First 1
if ($head -ne $remote) { throw 'The current commit is not the one on GitHub (main). Push first.' }
if (Invoke-Tool git -C $root ls-remote origin "refs/tags/$tag") { throw "$tag is already published. Raise the version." }

$ci = Invoke-Tool gh run list --repo $repo --workflow ci.yml --commit $head --json conclusion -q '.[0].conclusion'
if ($ci -ne 'success') { throw "The tests on GitHub have not passed for this commit (state: '$ci')." }

& (Join-Path $PSScriptRoot 'release-notes.ps1')
if ($DryRun) { Write-Host "`nAll checks passed. Nothing was published." -ForegroundColor Green; return }

Invoke-Tool git -C $root tag -a $tag -m "Clickzy $tag" $head
Invoke-Tool git -C $root push origin "refs/tags/$tag"
Write-Host "`nGitHub is building ${tag}: https://github.com/$repo/actions" -ForegroundColor Green
