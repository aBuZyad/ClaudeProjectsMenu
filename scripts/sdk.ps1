# Finds the tools of the Windows SDK. Dot-sourced.

function Resolve-SdkTool {
    param([Parameter(Mandatory)][string]$Name)
    $candidates = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64' -Directory -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Parent.Name } -Descending
    foreach ($dir in $candidates) {
        $p = Join-Path $dir.FullName $Name
        if (Test-Path $p) { return $p }
    }
    throw "Could not find $Name in the Windows SDK."
}
