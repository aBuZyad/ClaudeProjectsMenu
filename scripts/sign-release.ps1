#requires -Version 7.0
<#
.SYNOPSIS
    Sign a package with the release key. Used by .github/workflows/release.yml only.

.DESCRIPTION
    The key comes from SIGNING_KEY_BASE64 (a .pfx file) and SIGNING_KEY_PASSWORD. It must be
    the one whose public half is package/signing.cer, because users trust that certificate.
#>
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Package)

$ErrorActionPreference = 'Stop'
if (-not $env:SIGNING_KEY_BASE64 -or -not $env:SIGNING_KEY_PASSWORD) { throw 'The signing key is not set.' }
. (Join-Path $PSScriptRoot 'signing.ps1')
. (Join-Path $PSScriptRoot 'sdk.ps1')

$public = [Security.Cryptography.X509Certificates.X509Certificate2]::new((Resolve-Path (Join-Path $PSScriptRoot '..\package\signing.cer')).Path)
$pfx = New-TemporaryFile
try {
    [IO.File]::WriteAllBytes($pfx.FullName, [Convert]::FromBase64String($env:SIGNING_KEY_BASE64))
    $password = ConvertTo-SecureString $env:SIGNING_KEY_PASSWORD -AsPlainText -Force
    $key = Import-PfxCertificate -FilePath $pfx.FullName -CertStoreLocation Cert:\CurrentUser\My -Password $password
} finally { Remove-Item -LiteralPath $pfx.FullName }

try {
    if ($key.Thumbprint -ne $public.Thumbprint) { throw 'The key does not belong to package/signing.cer.' }
    Invoke-PackageSigning -Package $Package -Thumbprint $key.Thumbprint -SignTool (Resolve-SdkTool 'signtool.exe') -RequireTimestamp
} finally { Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($key.Thumbprint)" -DeleteKey }

$signature = Get-AuthenticodeSignature -LiteralPath $Package
if ($signature.SignerCertificate.Thumbprint -ne $public.Thumbprint) { throw 'The package is not signed with the release key.' }
if (-not $signature.TimeStamperCertificate) { throw 'The package has no time stamp.' }
Write-Host "Signed: $Package" -ForegroundColor Green
