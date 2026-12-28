#requires -Version 5.0
# Package signing. Dot-sourced.
#
# Releases are signed on GitHub with the release key (sign-release.ps1); its public half is
# package/signing.cer. The functions here make and use a separate key for packages built
# on one's own computer. It stays in that Windows account's certificate store, not exportable.

$SigningSubject = 'CN=Buzyacode'                       # must match AppxManifest.xml
$SigningName    = 'ClaudeProjectsMenu local key'   # tells it from other keys
$TimestampUrl   = 'http://timestamp.digicert.com'

# Both retired 2026-12-28. First: its key file was readable by every account on the computer.
# Second: it could not leave that computer, and releases are now signed on GitHub.
$RetiredThumbprints = @('65845F8EC355939BD8F89FFC58BF4596C1246E70', '366C2556A5A213704E61BA71CEEE8EAD4D113903')

function Get-SigningCert {
    Get-ChildItem Cert:\CurrentUser\My |
        Where-Object {
            $_.Subject -eq $SigningSubject -and $_.FriendlyName -eq $SigningName -and
            $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date) -and $_.Thumbprint -notin $RetiredThumbprints
        } |
        Sort-Object NotAfter -Descending | Select-Object -First 1
}

function New-SigningCert {
    New-SelfSignedCertificate `
        -Type Custom `
        -Subject $SigningSubject `
        -FriendlyName $SigningName `
        -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 `
        -KeyUsage DigitalSignature `
        -KeyExportPolicy NonExportable `
        -NotAfter (Get-Date).AddYears(5) `
        -CertStoreLocation 'Cert:\CurrentUser\My' `
        -TextExtension @(
            '2.5.29.37={text}1.3.6.1.5.5.7.3.3',   # extended key usage: code signing
            '2.5.29.19={text}'                     # basic constraints: not an authority
        )
}

# The time stamp keeps the signature valid after the certificate expires. Only a hash is
# sent to the time stamp server.
function Invoke-PackageSigning {
    param(
        [Parameter(Mandatory)][string]$Package,
        [Parameter(Mandatory)][string]$Thumbprint,
        [Parameter(Mandatory)][string]$SignTool,
        [switch]$RequireTimestamp
    )
    $ErrorActionPreference = 'Continue'   # signtool writes to stderr
    $sign = @('sign', '/fd', 'SHA256', '/sha1', $Thumbprint)
    foreach ($attempt in 1..3) {
        & $SignTool @sign /tr $TimestampUrl /td SHA256 $Package | Out-Host
        if ($LASTEXITCODE -eq 0) { return }
        Start-Sleep -Seconds 5
    }
    if ($RequireTimestamp) { throw "signtool could not sign $Package with a time stamp." }
    Write-Host 'No time stamp (offline?). Signing without one: fine for this computer, not for a release.' -ForegroundColor Yellow
    & $SignTool @sign $Package | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "signtool sign failed with exit $LASTEXITCODE." }
}
