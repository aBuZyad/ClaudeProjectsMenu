//! What the installer does. Everything runs with the user's own rights, except the
//! change of certificate trust, which a second, elevated copy of this program makes.
//! That way the package always goes to the person who started it, even when somebody
//! else's administrator password is typed.

use std::path::{Path, PathBuf};
use std::{fs, io};

use claude_projects_menu::logic::wt_fragment;
use windows::core::{Error, HSTRING, PCWSTR};
use windows::Foundation::Uri;
use windows::Management::Deployment::{AddPackageOptions, DeploymentResult, PackageManager};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::trust;

/// Depends on the publisher in AppxManifest.xml (`CN=Buzyacode`), not on the key.
const FAMILY: &str = "Buzyacode.ClaudeProjectsMenu_ek4g4dmkdew3e";
static PACKAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/package.msix"));
pub static CERTIFICATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/package.cer"));

pub fn has_package() -> bool { !PACKAGE.is_empty() && !CERTIFICATE.is_empty() }

/// The installed version and full name, if this user has the package.
pub fn installed() -> Option<(String, HSTRING)> {
    let found = PackageManager::new().ok()?
        .FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &FAMILY.into()).ok()?;
    let id = found.into_iter().next()?.Id().ok()?;
    let v = id.Version().ok()?;
    Some((format!("{}.{}.{}", v.Major, v.Minor, v.Build), id.FullName().ok()?))
}

/// File Explorer need not be restarted: Windows runs the menu in a process of its own.
pub fn install() -> Result<(), String> {
    if !trust::is_ready(CERTIFICATE) { elevated("--trust")?; }
    let folder = TempFolder::new().map_err(|e| format!("The package could not be unpacked.\n\n{e}"))?;
    let file = folder.0.join("ClaudeProjectsMenu.msix");
    fs::write(&file, PACKAGE).map_err(|e| format!("The package could not be unpacked.\n\n{e}"))?;
    add_package(&file).map_err(|e| format!("Windows could not install the package.\n\n{e}"))?;
    Ok(())
}

pub fn remove() -> Result<(), String> {
    if let Some((_, full_name)) = installed() {
        let result = PackageManager::new()
            .and_then(|m| m.RemovePackageAsync(&full_name))
            .and_then(|op| op.join());
        check(result).map_err(|e| format!("Windows could not remove the package.\n\n{e}"))?;
    }
    wt_fragment::remove_all();
    if trust::any_left(CERTIFICATE) { elevated("--untrust")?; }
    Ok(())
}

pub fn has_windows_terminal() -> bool {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join(r"Microsoft\WindowsApps\wt.exe"))
        // Not `exists`: it is an alias that cannot be followed.
        .is_some_and(|f| fs::symlink_metadata(f).is_ok())
}

fn add_package(file: &Path) -> Result<(), String> {
    let run = || {
        let options = AddPackageOptions::new()?;
        options.SetForceUpdateFromAnyVersion(true)?;
        options.SetForceAppShutdown(true)?; // an open Settings window would block an update
        let uri = Uri::CreateUri(&HSTRING::from(file.as_os_str()))?;
        PackageManager::new()?.AddPackageByUriAsync(&uri, &options)?.join()
    };
    check(run())
}

/// A deployment can end without an error code and still have failed.
fn check(result: windows::core::Result<DeploymentResult>) -> Result<(), String> {
    let result = result.map_err(|e| e.to_string())?;
    match result.ExtendedErrorCode() {
        Ok(code) if code.is_err() => {
            let text = result.ErrorText().map(|t| t.to_string_lossy()).unwrap_or_default();
            Err(if text.trim().is_empty() { Error::from(code).to_string() } else { text })
        }
        _ => Ok(()),
    }
}

/// Starts this program again as administrator with `argument` and waits for it.
fn elevated(argument: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (exe, argument) = (HSTRING::from(exe.as_os_str()), HSTRING::from(argument));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: windows::core::w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(argument.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: the strings outlive the call, and the process handle is closed once.
    let code = unsafe {
        if let Err(e) = ShellExecuteExW(&mut info) {
            return Err(if e.code() == ERROR_CANCELLED.to_hresult() {
                "Windows asks for your approval once, so that it can trust this program. \
                 Start Setup again and choose Yes.".into()
            } else { e.to_string() });
        }
        let mut code = 1;
        WaitForSingleObject(info.hProcess, INFINITE);
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        code
    };
    if code == 0 { Ok(()) } else { Err(format!("The certificate could not be changed (code {code}).")) }
}

/// A new folder, deleted with its contents at the end.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new() -> io::Result<Self> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("claude-projects-setup-{}-{nanos}", std::process::id()));
        fs::create_dir(&dir)?; // fails if it already exists
        Ok(Self(dir))
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
