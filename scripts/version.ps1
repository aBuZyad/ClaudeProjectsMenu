# The project version lives in one place: [workspace.package] in Cargo.toml.
# Dot-sourced by build.ps1, install.ps1 and make-bundle.ps1.

function Get-ProjectVersion {
    param([Parameter(Mandatory)][string]$Root)
    $toml = Get-Content -LiteralPath (Join-Path $Root 'Cargo.toml') -Raw -ErrorAction Stop
    if ($toml -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"') {
        throw 'No X.Y.Z version found in Cargo.toml.'
    }
    $Matches[1]
}
