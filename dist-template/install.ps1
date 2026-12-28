#requires -Version 5.1
<#
.SYNOPSIS
    تثبيت Claude Projects Menu — نسخة المستخدم النهائي.
    Install Claude Projects Menu (end-user redistributable).

.DESCRIPTION
    يقوم بـ 3 خطوات فقط:
      1. يُضيف شهادة التوقيع إلى LocalMachine\TrustedPeople (يتطلب Admin).
      2. يثبّت الحزمة عبر Add-AppxPackage.
      3. يُعيد تشغيل Explorer لتحميل الإضافة الجديدة.

    لا يبني من المصدر، لا يُولّد شهادة — كل ذلك تمّ قبل التوزيع.

.EXAMPLE
    .\install.ps1
    # يرفع صلاحياته تلقائياً إلى Admin إذا لزم

.NOTES
    الشهادة مطلوبة مرة واحدة فقط. عند الإزالة (uninstall.ps1) يمكنك اختيار
    حذفها أيضاً بـ -RemoveCert.
#>

[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

# =============================================================================
# Self-elevate to Admin if needed
# =============================================================================

function Test-IsAdmin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    ([Security.Principal.WindowsPrincipal]$id).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator)
}

if (-not (Test-IsAdmin)) {
    Write-Host ''
    Write-Host '=== Claude Projects Menu ===' -ForegroundColor Cyan
    Write-Host 'يحتاج صلاحيات Administrator مرة واحدة لتثبيت شهادة التوقيع.' -ForegroundColor Yellow
    Write-Host '(Administrator required once to trust the signing certificate.)' -ForegroundColor DarkGray
    Write-Host ''
    Write-Host 'سيُعاد تشغيل السكربت بصلاحيات Admin الآن...' -ForegroundColor Yellow
    Write-Host ''

    # إعادة تشغيل بصلاحيات Admin — نستخدم powershell.exe (مضمون على كل Win11)
    try {
        Start-Process powershell.exe `
            -Verb RunAs `
            -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"") `
            -ErrorAction Stop
    } catch {
        Write-Host ''
        Write-Host 'فشل الحصول على صلاحيات Admin. الرجاء تشغيل السكربت يدوياً بصلاحيات Administrator.' -ForegroundColor Red
        Write-Host '(Could not elevate. Please right-click install.ps1 and choose "Run as Administrator".)' -ForegroundColor DarkGray
        Read-Host 'اضغط Enter للإغلاق'
    }
    exit 0
}

# =============================================================================
# Resolve bundle paths (relative to this script)
# =============================================================================

$root = $PSScriptRoot
$msix = Join-Path $root 'ClaudeProjectsMenu-v{{VERSION}}.msix'
$cer  = Join-Path $root 'ClaudeProjectsMenu.cer'

if (-not (Test-Path $msix)) {
    Write-Host "الملف غير موجود: $msix" -ForegroundColor Red
    Write-Host "(MSIX missing. Make sure install.ps1, the .msix, and the .cer are in the same folder.)" -ForegroundColor DarkGray
    Read-Host 'اضغط Enter للإغلاق'
    exit 1
}
if (-not (Test-Path $cer)) {
    Write-Host "الشهادة غير موجودة: $cer" -ForegroundColor Red
    Write-Host "(Certificate missing.)" -ForegroundColor DarkGray
    Read-Host 'اضغط Enter للإغلاق'
    exit 1
}

# =============================================================================
# Header
# =============================================================================

Write-Host ''
Write-Host '============================================' -ForegroundColor DarkCyan
Write-Host '   Claude Projects Menu — Installation' -ForegroundColor Cyan
Write-Host '   تثبيت قائمة مشاريع Claude في قائمة يمين كليك' -ForegroundColor DarkGray
Write-Host '============================================' -ForegroundColor DarkCyan
Write-Host ''

# =============================================================================
# Step 1: Trust certificate
# =============================================================================

Write-Host '[1/3] تثبيت شهادة التوقيع...' -ForegroundColor Cyan
Write-Host '      (Trusting the signing certificate)' -ForegroundColor DarkGray

# The certificate this bundle was built with; anything else is refused.
$thumbprint = '{{THUMBPRINT}}'
# Key retired on 2026-12-28 and replaced. Trust in it is withdrawn at the end.
$retired = @('65845F8EC355939BD8F89FFC58BF4596C1246E70', '366C2556A5A213704E61BA71CEEE8EAD4D113903')

try {
    $found = (New-Object Security.Cryptography.X509Certificates.X509Certificate2 $cer).Thumbprint
    if ($found -ne $thumbprint) { throw "unexpected certificate $found" }
    if (Test-Path "Cert:\LocalMachine\TrustedPeople\$thumbprint") {
        Write-Host '      موجودة بالفعل' -ForegroundColor DarkGray
    } else {
        Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople -ErrorAction Stop | Out-Null
        Write-Host '      أُضيفت' -ForegroundColor Green
    }
} catch {
    Write-Host "      فشل إضافة الشهادة: $_" -ForegroundColor Red
    Read-Host 'اضغط Enter للإغلاق'
    exit 2
}

# =============================================================================
# Step 2: Install MSIX
# =============================================================================

Write-Host ''
Write-Host '[2/3] تثبيت الحزمة...' -ForegroundColor Cyan
Write-Host '      (Installing the MSIX package)' -ForegroundColor DarkGray

$existing = Get-AppxPackage -Name 'Buzyacode.ClaudeProjectsMenu' -ErrorAction SilentlyContinue
if ($existing) {
    Write-Host "      إصدار موجود ($($existing.Version)) — سيُستبدل" -ForegroundColor DarkGray
}

try {
    Add-AppxPackage -Path $msix -ForceUpdateFromAnyVersion -ErrorAction Stop
    Write-Host '      تم التثبيت بنجاح' -ForegroundColor Green
} catch {
    Write-Host "      فشل التثبيت: $_" -ForegroundColor Red
    Write-Host '      تأكّد من أن نسخة Windows لديك 11 (build 19041+)' -ForegroundColor Yellow
    Read-Host 'اضغط Enter للإغلاق'
    exit 3
}

# الشهادة القديمة لم تعد لازمة بعد تثبيت الحزمة الجديدة
foreach ($store in 'TrustedPeople', 'Root') {
    foreach ($t in $retired) {
        $old = "Cert:\LocalMachine\$store\$t"
        if (Test-Path $old) {
            try {
                Remove-Item -LiteralPath $old -ErrorAction Stop
                Write-Host "      أُزيلت الشهادة القديمة من $store" -ForegroundColor DarkGray
            } catch {
                Write-Host "      تعذّرت إزالة الشهادة القديمة من ${store}: $_" -ForegroundColor Yellow
            }
        }
    }
}

# =============================================================================
# Step 3: Restart Explorer
# =============================================================================

Write-Host ''
Write-Host '[3/3] إعادة تشغيل File Explorer لتحميل الإضافة...' -ForegroundColor Cyan
Write-Host '      (Restarting Explorer so the new extension loads)' -ForegroundColor DarkGray

try {
    Stop-Process -Name explorer -Force -ErrorAction Stop
    Start-Sleep -Seconds 2
    # Windows يُعيد تشغيل Explorer تلقائياً. إذا لم يفعل (نادر):
    if (-not (Get-Process -Name explorer -ErrorAction SilentlyContinue)) {
        Start-Process explorer
    }
    Write-Host '      تم' -ForegroundColor Green
} catch {
    Write-Host '      تعذّر إعادة تشغيل Explorer تلقائياً — أعد تشغيل الجهاز يدوياً' -ForegroundColor Yellow
}

# =============================================================================
# Success
# =============================================================================

Write-Host ''
Write-Host '============================================' -ForegroundColor Green
Write-Host '  ✓ تم التثبيت بنجاح!' -ForegroundColor Green
Write-Host '============================================' -ForegroundColor Green
Write-Host ''
Write-Host 'طريقة الاستخدام:' -ForegroundColor Cyan
Write-Host '  1. اضغط يمين كليك على أي مجلد'
Write-Host '  2. اختر "Show more options" (إن لزم)'
Write-Host '  3. ابحث عن "Claude Projects ▸"'
Write-Host '  4. اختر أي مشروع من القائمة → يفتح تبويب Windows Terminal ملوّن بعنوان المشروع'
Write-Host ''
Write-Host 'ملاحظات:' -ForegroundColor Cyan
Write-Host '  • الأداة تقرأ قائمة المشاريع من ~/.claude/projects/ تلقائياً'
Write-Host '  • لإعدادات اللون والمسار: اختر "Settings" من داخل القائمة نفسها'
Write-Host '  • للإلغاء: شغّل uninstall.ps1'
Write-Host ''
Read-Host 'اضغط Enter للإغلاق'
