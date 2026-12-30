//! Thin wrapper around the `claude-projects-menu-launcher.exe` helper.
//!
//! # Why we don't call wt.exe directly from the DLL
//!
//! The DLL is loaded inside an MSIX container (package identity is applied when
//! the shell verb is invoked). Writes from a packaged process to
//! `%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\…` get silently
//! redirected into the per-package LocalCache path — WT never sees them and the
//! `--profile {guid}` launch falls back to the default profile.
//!
//! The fix is to spawn a sibling binary (`claude-projects-menu-launcher.exe`,
//! bundled in the package next to this DLL) using `CreateProcessW` with the
//! `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY =
//! PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE` attribute. That
//! attribute is Microsoft's documented way for a packaged parent to spawn an
//! unpackaged child. The launcher then runs with no package identity, writes
//! the WT fragment to the real path, and invokes `wt.exe`.
//!
//! See `UpdateProcThreadAttribute`:
//! <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute>
//!
//! # Fallback
//!
//! If BREAKAWAY spawning fails for any reason, we fall back to a plain
//! `std::process::Command::spawn`. That child WILL inherit package identity and
//! the fragment write will get redirected; the tab will still open at the right
//! folder, just without the stable title/color. This is strictly worse than
//! success, but it's better than no tab at all.

use std::path::{Path, PathBuf};

use crate::logic::dll_path::dll_folder;

const LAUNCHER_EXE: &str = "claude-projects-menu-launcher.exe";
const INCOMPLETE: &str =
    "A part of Clickzy is missing or was blocked.\n\nInstall Clickzy again to fix this.";

/// What to open. See `launcher/src/main.rs` for the matching command line.
#[derive(Debug, Clone)]
pub struct Tab {
    pub name: String,
    /// The project's folder; `None` = a tool.
    pub folder: Option<PathBuf>,
    pub color: String,
    pub command: String,
    /// An icon file for the tab; `None` = the usual one.
    pub icon: Option<PathBuf>,
    /// Empty or `None` = let Windows Terminal decide.
    pub window_id: Option<String>,
    /// Where the launcher records errors.
    pub data_dir: Option<PathBuf>,
}

/// Opens a new tab for a project or a tool. Non-blocking: spawn returns
/// immediately; the launcher does fragment write + wt.exe invoke, and tells the
/// user if one of them fails. `Err` is a message for the user.
pub fn open_tab(tab: &Tab) -> Result<(), String> {
    spawn_launcher(&tab_args(tab))
}

fn tab_args(tab: &Tab) -> Vec<String> {
    let mode = if tab.folder.is_some() { "project" } else { "tool" };
    let mut args: Vec<String> = ["--mode", mode, "--name", &tab.name, "--color", &tab.color].map(String::from).into();
    let text = |p: &Option<PathBuf>| p.as_ref().map(|p| p.to_string_lossy().into_owned());
    for (flag, value) in [
        ("--path", text(&tab.folder)), ("--command", Some(tab.command.clone())), ("--icon", text(&tab.icon)),
        ("--window", tab.window_id.clone()), ("--data", text(&tab.data_dir)),
    ] {
        if let Some(v) = value.filter(|v| !v.trim().is_empty()) {
            args.extend([flag.to_string(), v]);
        }
    }
    args
}

/// Deletes the tab profiles of projects whose folder is gone, and waits for it.
#[cfg(windows)]
pub fn prune_stale_tabs() -> Result<(), String> {
    run_launcher(&["--mode".into(), "prune".into()], 10_000)
}

/// Brings the tab profiles of all projects in line with the saved settings, and
/// waits for it.
#[cfg(windows)]
pub fn sync_tabs(data_dir: &Path) -> Result<(), String> {
    run_launcher(&["--mode".into(), "sync".into(), "--data".into(), data_dir.to_string_lossy().into_owned()], 10_000)
}

/// Asks GitHub for the newest version now, and waits for the answer. It is then in
/// `update::latest`. The launcher's network steps have shorter limits than this one.
#[cfg(windows)]
pub fn check_for_update(data_dir: &Path) -> Result<(), String> {
    run_launcher(&["--mode".into(), "check-update".into(), "--data".into(), data_dir.to_string_lossy().into_owned()], 30_000)
}

/// Runs the launcher to its end. No fallback to a plain spawn: that child would act
/// on the redirected folder.
#[cfg(windows)]
fn run_launcher(args: &[String], timeout_ms: u32) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

    let exe = locate_launcher().ok_or("launcher not found")?;
    let process = spawn_breakaway(&exe, args).map_err(|e| e.to_string())?;
    let handle = HANDLE(process.as_raw_handle());
    if unsafe { WaitForSingleObject(handle, timeout_ms) } != WAIT_OBJECT_0 {
        return Err("launcher did not finish in time".into());
    }
    let mut code = 0u32;
    unsafe { GetExitCodeProcess(handle, &mut code) }.map_err(|e| e.to_string())?;
    match code {
        0 => Ok(()),
        5 => Err("some files could not be changed".into()),
        6 => Err("GitHub could not be reached".into()),
        n => Err(format!("launcher exited with code {n}")),
    }
}

/// Launches the Settings UI executable.
///
/// Search order:
///   1. `<install_root>\claude-projects-menu-settings.exe`   (MSIX install layout)
///   2. `<install_root>\bin\claude-projects-menu-settings.exe`
///   3. `<install_root>\settings-ui\target\release\claude-projects-menu-settings.exe` (dev)
pub fn launch_settings_ui(install_root: &Path) -> Result<(), String> {
    let candidates = [
        install_root.join("claude-projects-menu-settings.exe"),
        install_root.join("bin").join("claude-projects-menu-settings.exe"),
        install_root.join("settings-ui").join("target").join("release").join("claude-projects-menu-settings.exe"),
    ];
    for exe in candidates.iter() {
        if exe.is_file() {
            let cmd = std::process::Command::new(exe);
            return spawn_detached(cmd).map(drop)
                .map_err(|e| format!("The Settings window could not be opened.\n\n{e}"));
        }
    }
    Err(INCOMPLETE.into())
}

// ============================================================================
// Launcher spawning — BREAKAWAY first, plain spawn as fallback.
// ============================================================================

fn spawn_launcher(args: &[String]) -> Result<(), String> {
    // Without the launcher nothing useful can be done from inside the package:
    // writes would be virtualized and WT wouldn't see the profile.
    let exe = locate_launcher().ok_or(INCOMPLETE)?;

    #[cfg(windows)]
    if spawn_breakaway(&exe, args).is_ok() {
        return Ok(());
    }

    // Fallback: plain Command spawn. Child inherits package identity and the
    // fragment write gets virtualized; tab opens but without title/color.
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(args);
    spawn_detached(cmd).map(drop).map_err(|e| format!("The tab could not be opened.\n\n{e}"))
}

fn locate_launcher() -> Option<std::path::PathBuf> {
    let folder = dll_folder()?;
    let candidates = [
        folder.join(LAUNCHER_EXE),
        folder.join("bin").join(LAUNCHER_EXE),
        folder.join("target").join("release").join(LAUNCHER_EXE),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

// ----------------------------------------------------------------------------
// CreateProcessW with PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY = BREAKAWAY.
// ----------------------------------------------------------------------------

#[cfg(windows)]
fn spawn_breakaway(exe: &Path, args: &[String]) -> windows::core::Result<std::os::windows::io::OwnedHandle> {
    use std::mem::size_of;
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use std::ptr::null_mut;

    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, InitializeProcThreadAttributeList,
        UpdateProcThreadAttribute, LPPROC_THREAD_ATTRIBUTE_LIST,
        PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY, PROCESS_INFORMATION,
        STARTUPINFOEXW, CREATE_NO_WINDOW, DETACHED_PROCESS, EXTENDED_STARTUPINFO_PRESENT,
    };

    const PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE: u32 = 0x00000001;

    // 1) Build a properly-quoted command line.
    let cmdline = build_cmdline(exe, args);
    let mut cmdline_w: Vec<u16> = cmdline.encode_utf16().chain(std::iter::once(0)).collect();

    // 2) Allocate the attribute list. First call with a null list returns the
    //    required size in `size` (and deliberately fails with
    //    ERROR_INSUFFICIENT_BUFFER); second call initializes into our buffer.
    let mut size: usize = 0;
    unsafe {
        let _ = InitializeProcThreadAttributeList(
            None,
            1,
            None,
            &mut size,
        );
    }
    if size == 0 {
        return Err(windows::core::Error::from_thread());
    }
    let mut attr_buf: Vec<u8> = vec![0u8; size];
    let attr_list = LPPROC_THREAD_ATTRIBUTE_LIST(attr_buf.as_mut_ptr() as *mut _);

    unsafe { InitializeProcThreadAttributeList(Some(attr_list), 1, None, &mut size)? };

    // 3) Set the DESKTOP_APP_POLICY = BREAKAWAY_ENABLE_PROCESS_TREE.
    let policy: u32 = PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE;
    let result = unsafe {
        UpdateProcThreadAttribute(
            attr_list,
            0,
            PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY as usize,
            Some(&policy as *const u32 as *const _),
            size_of::<u32>(),
            None,
            None,
        )
    };
    if let Err(e) = result {
        unsafe { DeleteProcThreadAttributeList(attr_list); }
        return Err(e);
    }

    // 4) STARTUPINFOEXW with lpAttributeList set.
    let mut startup: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    startup.StartupInfo.cb      = size_of::<STARTUPINFOEXW>() as u32;
    startup.lpAttributeList     = attr_list;

    let mut proc_info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    // EXTENDED_STARTUPINFO_PRESENT tells CreateProcessW to read lpStartupInfo as
    // STARTUPINFOEXW (with the attribute list) instead of plain STARTUPINFOW.
    let creation_flags =
        CREATE_NO_WINDOW | DETACHED_PROCESS | EXTENDED_STARTUPINFO_PRESENT;

    let cp_result = unsafe {
        CreateProcessW(
            None,
            Some(PWSTR(cmdline_w.as_mut_ptr())),
            None,
            None,
            false,
            creation_flags,
            None,
            None,
            &startup as *const STARTUPINFOEXW as *const _,
            &mut proc_info,
        )
    };

    // 5) Clean up regardless of outcome.
    unsafe {
        DeleteProcThreadAttributeList(attr_list);
        if !proc_info.hThread.is_invalid()  { let _ = CloseHandle(proc_info.hThread);  }
    }

    cp_result?;

    // Keep `attr_buf` alive through CreateProcessW. Explicit binding keeps
    // clippy happy and documents intent.
    let _ = attr_buf;
    let _ = null_mut::<u8>();
    // SAFETY: CreateProcessW succeeded, so this is an open handle only we own.
    Ok(unsafe { OwnedHandle::from_raw_handle(proc_info.hProcess.0) })
}

/// Quotes an argv into a single Windows command-line string per the rules in
/// <https://learn.microsoft.com/en-us/cpp/c-runtime-library/parsing-cpp-command-line-arguments>.
/// Each argument is wrapped in double quotes; embedded `"` is escaped as `\"`
/// and a run of backslashes preceding a quote is doubled.
fn build_cmdline(exe: &Path, args: &[String]) -> String {
    let mut s = String::new();
    push_quoted(&mut s, &exe.display().to_string());
    for a in args {
        s.push(' ');
        push_quoted(&mut s, a);
    }
    s
}

pub(crate) fn push_quoted(out: &mut String, arg: &str) {
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => {
                backslashes += 1;
                out.push('\\');
            }
            '"' => {
                // Double any pending backslashes, then escape the quote.
                for _ in 0..backslashes { out.push('\\'); }
                backslashes = 0;
                out.push('\\');
                out.push('"');
            }
            _ => {
                backslashes = 0;
                out.push(c);
            }
        }
    }
    // Closing quote: also double any trailing backslashes so they aren't
    // consumed by the closing `"`.
    for _ in 0..backslashes { out.push('\\'); }
    out.push('"');
}

// ----------------------------------------------------------------------------
// Simple detached spawn (used for fallback + Settings UI).
// ----------------------------------------------------------------------------

#[cfg(windows)]
fn spawn_detached(mut cmd: std::process::Command) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    cmd.spawn()
}

#[cfg(not(windows))]
fn spawn_detached(mut cmd: std::process::Command) -> std::io::Result<std::process::Child> {
    cmd.spawn()
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn quoting_wraps_simple_arg() {
        let s = build_cmdline(Path::new(r"C:\tool.exe"), &["simple".into()]);
        assert_eq!(s, r#""C:\tool.exe" "simple""#);
    }

    #[test]
    fn quoting_escapes_internal_quotes() {
        let s = build_cmdline(Path::new("tool"), &[r#"a"b"#.into()]);
        assert_eq!(s, r#""tool" "a\"b""#);
    }

    #[test]
    fn quoting_doubles_backslashes_before_quote() {
        // Input: a\"  → output should have two backslashes before the escaped quote.
        let s = build_cmdline(Path::new("tool"), &[r#"a\"b"#.into()]);
        assert_eq!(s, r#""tool" "a\\\"b""#);
    }

    #[test]
    fn quoting_doubles_trailing_backslashes() {
        // Input: a\  → output: "a\\" (trailing backslash doubled before closing quote).
        let s = build_cmdline(Path::new("tool"), &[r"a\".into()]);
        assert_eq!(s, r#""tool" "a\\""#);
    }

    /// Regression: a wrong attribute number (22, the pseudoconsole one) made this
    /// fail on every call, hidden by the fallback in `spawn_launcher`.
    #[cfg(windows)]
    #[test]
    fn breakaway_spawn_works() {
        let cmd = std::env::var_os("ComSpec").unwrap();
        spawn_breakaway(Path::new(&cmd), &["/c".into(), "exit".into()]).unwrap();
    }

    #[test]
    fn a_tool_has_no_folder_and_empty_values_are_left_out() {
        let mut tab = Tab {
            name: "n".into(), folder: None, color: "#1".into(), command: "ping 1.1.1.1".into(),
            icon: None, window_id: Some(" ".into()), data_dir: None,
        };
        assert_eq!(tab_args(&tab), ["--mode", "tool", "--name", "n", "--color", "#1", "--command", "ping 1.1.1.1"]);
        tab.folder = Some(r"C:\a".into());
        tab.command.clear();
        tab.icon = Some(r"C:\i.ico".into());
        assert_eq!(tab_args(&tab), ["--mode", "project", "--name", "n", "--color", "#1", "--path", r"C:\a", "--icon", r"C:\i.ico"]);
    }

    #[test]
    fn missing_settings_exe_is_reported() {
        let bogus = std::path::PathBuf::from(r"Z:\nonexistent-install-root-123");
        assert!(launch_settings_ui(&bogus).is_err());
    }
}
