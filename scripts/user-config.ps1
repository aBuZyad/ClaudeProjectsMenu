#requires -Version 7.0
# Keeps the user's settings across a reinstall. Dot-sourced by install.ps1.
#
# Remove-AppxPackage deletes the package's LocalCache, which is where MSIX
# redirects the Settings UI's config.json. -PreserveApplicationData cannot help:
# Windows supports it only for packages deployed in developer mode.
#
# The "pending" copy exists only between Backup and Restore. If an install fails
# halfway, it stays on disk and the next install.ps1 run restores it.

function Copy-FileVerified {
    param(
        [Parameter(Mandatory)][string]$From,
        [Parameter(Mandatory)][string]$To
    )
    $dir = Split-Path $To -Parent
    if (-not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force -ErrorAction Stop | Out-Null
    }
    # Copy to a temp name first so a failed copy never replaces a good file.
    $tmp = "$To.tmp"
    Copy-Item -LiteralPath $From -Destination $tmp -Force -ErrorAction Stop
    $want = (Get-FileHash -LiteralPath $From -Algorithm SHA256 -ErrorAction Stop).Hash
    $got  = (Get-FileHash -LiteralPath $tmp  -Algorithm SHA256 -ErrorAction Stop).Hash
    if ($want -ne $got) { throw "Copy of $From to $To is corrupt." }
    Move-Item -LiteralPath $tmp -Destination $To -Force -ErrorAction Stop
}

# Saves the live config. Throws on failure, so the caller never removes the
# package without a verified copy. Does nothing when there is no live config.
function Backup-UserConfig {
    param(
        [Parameter(Mandatory)][string]$LivePath,
        [Parameter(Mandatory)][string]$PendingPath
    )
    if (-not (Test-Path -LiteralPath $LivePath -PathType Leaf)) { return }
    Copy-FileVerified -From $LivePath -To $PendingPath
    Write-Host "      Settings saved to $PendingPath" -ForegroundColor DarkGray
}

# Puts a pending copy back, then keeps it as $LastPath. A config that already
# exists is newer than the pending copy, so it is never overwritten.
function Restore-UserConfig {
    param(
        [Parameter(Mandatory)][string]$LivePath,
        [Parameter(Mandatory)][string]$PendingPath,
        [Parameter(Mandatory)][string]$LastPath
    )
    if (-not (Test-Path -LiteralPath $PendingPath -PathType Leaf)) { return }
    if (Test-Path -LiteralPath $LivePath -PathType Leaf) {
        Write-Host '      Settings already present - not overwritten.' -ForegroundColor DarkGray
    } else {
        Copy-FileVerified -From $PendingPath -To $LivePath
        Write-Host '      Settings restored.' -ForegroundColor Green
    }
    Move-Item -LiteralPath $PendingPath -Destination $LastPath -Force -ErrorAction Stop
}
