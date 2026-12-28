#requires -Version 7.0
# Regression test for settings loss on `install.ps1 -Force`.
# Works in a temp folder only. Run: pwsh -File tests/user-config.Tests.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\scripts\user-config.ps1')

$script:failed = 0
function Assert-That([bool]$Ok, [string]$Name) {
    if ($Ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name"; $script:failed++ }
}

$base = Join-Path ([IO.Path]::GetTempPath()) ("cpm-test-" + [guid]::NewGuid())
$pkg  = Join-Path $base 'pkg'
$p = @{ LivePath = Join-Path $pkg 'LocalCache\config.json'; PendingPath = Join-Path $base 'bin\pending.json' }
$last = Join-Path $base 'bin\last.json'
function Set-Live([string]$Text) {
    New-Item -ItemType Directory -Path (Split-Path $p.LivePath) -Force | Out-Null
    [IO.File]::WriteAllText($p.LivePath, $Text)
}

try {
    New-Item -ItemType Directory -Path $base | Out-Null

    Backup-UserConfig @p
    Restore-UserConfig @p -LastPath $last
    Assert-That (-not (Test-Path $p.LivePath) -and -not (Test-Path $p.PendingPath)) 'no settings: nothing is created'

    $text = '{"theme":"dark","label":"' + [char]0x0645 + '"}'
    Set-Live $text
    Backup-UserConfig @p
    Remove-Item $pkg -Recurse -Force          # what Remove-AppxPackage does
    Restore-UserConfig @p -LastPath $last
    Assert-That ([IO.File]::ReadAllText($p.LivePath) -ceq $text) 'settings survive package removal'
    Assert-That (-not (Test-Path $p.PendingPath) -and (Test-Path $last)) 'pending copy becomes the last copy'

    Backup-UserConfig @p
    Remove-Item $pkg -Recurse -Force          # install fails here; script runs again
    Backup-UserConfig @p
    Restore-UserConfig @p -LastPath $last
    Assert-That ([IO.File]::ReadAllText($p.LivePath) -ceq $text) 'interrupted install recovers on the next run'

    Backup-UserConfig @p
    Set-Live 'newer'
    Restore-UserConfig @p -LastPath $last
    Assert-That ([IO.File]::ReadAllText($p.LivePath) -ceq 'newer') 'newer settings are not overwritten'

    $lock = [IO.File]::Open($p.LivePath, 'Open', 'ReadWrite', 'None')
    $threw = $false
    try { Backup-UserConfig @p } catch { $threw = $true } finally { $lock.Dispose() }
    Assert-That $threw 'unreadable settings stop the reinstall'
}
finally { if (Test-Path $base) { Remove-Item $base -Recurse -Force } }

if ($script:failed) { exit 1 }
