#requires -Version 7.0
# Runs every automated test. GitHub runs it for every change.
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$cargo = (Get-Command cargo.exe -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }

Push-Location $root
try {
    & $cargo test --locked --workspace --release --quiet
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed.' }
    foreach ($t in Get-ChildItem (Join-Path $root 'tests') -Filter '*.Tests.ps1') {
        pwsh -NoProfile -File $t.FullName
        if ($LASTEXITCODE -ne 0) { throw "$($t.Name) failed." }
    }
} finally { Pop-Location }
Write-Host 'All tests passed.' -ForegroundColor Green
