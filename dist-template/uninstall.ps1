#requires -Version 5.1
<#
.SYNOPSIS
    إلغاء تثبيت Claude Projects Menu.
    Uninstall Claude Projects Menu.

.PARAMETER RemoveCert
    يحذف شهادة Buzyacode من LocalMachine\TrustedPeople + Root.
    تحتاج صلاحيات Admin. مفيد لو ما بتعيد التثبيت أبداً.

.PARAMETER RemoveFragments
    يحذف ملفات WT fragments في %LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\ClaudeProjects\
    (بشكل تلقائي: تبقى موجودة لكن بـ hidden:true فلا تُزعج).

.EXAMPLE
    .\uninstall.ps1                      # إزالة الحزمة فقط
    .\uninstall.ps1 -RemoveCert          # + حذف الشهادة
    .\uninstall.ps1 -RemoveFragments     # + تنظيف fragments
#>

[CmdletBinding()]
param(
    [switch]$RemoveCert,
    [switch]$RemoveFragments
)

$ErrorActionPreference = 'Stop'

function Test-IsAdmin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    ([Security.Principal.WindowsPrincipal]$id).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator)
}

# نحتاج Admin فقط لـ RemoveCert
if ($RemoveCert -and -not (Test-IsAdmin)) {
    Write-Host 'حذف الشهادة يتطلب صلاحيات Admin. سيُعاد تشغيل السكربت...' -ForegroundColor Yellow
    $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-RemoveCert')
    if ($RemoveFragments) { $argList += '-RemoveFragments' }
    Start-Process powershell.exe -Verb RunAs -ArgumentList $argList
    exit 0
}

Write-Host ''
Write-Host '============================================' -ForegroundColor DarkCyan
Write-Host '   Claude Projects Menu — Uninstall' -ForegroundColor Cyan
Write-Host '============================================' -ForegroundColor DarkCyan
Write-Host ''

# =============================================================================
# Step 1: Remove package
# =============================================================================

Write-Host '[1] إزالة الحزمة...' -ForegroundColor Cyan
$pkg = Get-AppxPackage -Name 'Buzyacode.ClaudeProjectsMenu' -ErrorAction SilentlyContinue
if ($pkg) {
    try {
        Remove-AppxPackage -Package $pkg.PackageFullName -ErrorAction Stop
        Write-Host "    تمّت الإزالة ($($pkg.PackageFullName))" -ForegroundColor Green
    } catch {
        Write-Host "    فشل الإزالة: $_" -ForegroundColor Red
    }
} else {
    Write-Host '    الحزمة غير مُثبّتة — تخطّي' -ForegroundColor DarkGray
}

# =============================================================================
# Step 2 (optional): Remove certificate
# =============================================================================

if ($RemoveCert) {
    Write-Host ''
    Write-Host '[2] حذف الشهادة...' -ForegroundColor Cyan
    $certSubject = 'CN=Buzyacode'
    $stores = @('Cert:\LocalMachine\TrustedPeople', 'Cert:\LocalMachine\Root')
    foreach ($store in $stores) {
        $certs = Get-ChildItem -Path $store -ErrorAction SilentlyContinue |
            Where-Object { $_.Subject -eq $certSubject }
        if ($certs) {
            foreach ($c in $certs) {
                try {
                    Remove-Item -Path $c.PSPath -Force
                    Write-Host "    حُذفت من $store (thumbprint: $($c.Thumbprint.Substring(0,12))...)" -ForegroundColor Green
                } catch {
                    Write-Host "    فشل الحذف من ${store}: $_" -ForegroundColor Red
                }
            }
        } else {
            Write-Host "    لا توجد شهادة في $store" -ForegroundColor DarkGray
        }
    }
}

# =============================================================================
# Step 3 (optional): Clean WT fragments
# =============================================================================

if ($RemoveFragments) {
    Write-Host ''
    Write-Host '[3] تنظيف WT fragments...' -ForegroundColor Cyan
    $fragDir = Join-Path $env:LOCALAPPDATA 'Microsoft\Windows Terminal\Fragments\ClaudeProjects'
    if (Test-Path $fragDir) {
        $files = Get-ChildItem -Path $fragDir -Filter '*.json' -ErrorAction SilentlyContinue
        if ($files) {
            foreach ($f in $files) {
                Remove-Item $f.FullName -Force
            }
            Write-Host "    حُذفت $($files.Count) ملفات fragment من $fragDir" -ForegroundColor Green
        } else {
            Write-Host '    لا توجد ملفات fragments للحذف' -ForegroundColor DarkGray
        }
        # حاول حذف المجلد لو صار فارغ
        if (-not (Get-ChildItem -Path $fragDir -ErrorAction SilentlyContinue)) {
            Remove-Item $fragDir -Force -ErrorAction SilentlyContinue
            Write-Host '    تمّ حذف المجلد الفارغ' -ForegroundColor DarkGray
        }
    } else {
        Write-Host '    المجلد غير موجود — تخطّي' -ForegroundColor DarkGray
    }
}

# =============================================================================
# Done
# =============================================================================

Write-Host ''
Write-Host '============================================' -ForegroundColor Green
Write-Host '  ✓ تمّ' -ForegroundColor Green
Write-Host '============================================' -ForegroundColor Green
Write-Host ''

if (-not $RemoveCert) {
    Write-Host 'ملاحظة:' -ForegroundColor DarkGray
    Write-Host '  الشهادة ما زالت مثبّتة (للسماح بإعادة التثبيت لاحقاً بدون Admin).'
    Write-Host '  لحذفها أيضاً: .\uninstall.ps1 -RemoveCert'
    Write-Host ''
}
if (-not $RemoveFragments) {
    Write-Host '  ملفات WT fragments باقية (hidden:true فلا تظهر في قائمة WT).'
    Write-Host '  لحذفها: .\uninstall.ps1 -RemoveFragments'
    Write-Host ''
}

Read-Host 'اضغط Enter للإغلاق'
