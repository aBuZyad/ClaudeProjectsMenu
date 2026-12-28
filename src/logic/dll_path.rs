//! Locates THIS loaded DLL on disk, so sibling assets (config.json,
//! claude-tab-init.ps1, icons/) can be found regardless of the hosting
//! process (explorer.exe, WT surrogate, etc.).
//!
//! Windows' `GetModuleFileNameW(NULL, ...)` returns the CALLING process's
//! executable path. Inside a shell extension, that's `explorer.exe`, which
//! tells us nothing about where our DLL lives. We resolve the DLL's own
//! `HMODULE` via `GetModuleHandleExW` with `FROM_ADDRESS`, passing a pointer
//! to a function in this crate, then ask for that module's file name.

use std::path::{Path, PathBuf};

/// Returns the directory containing the currently-loaded `claude_projects_menu.dll`
/// (or the settings EXE when linked from there). `None` on non-Windows or lookup
/// failure.
#[cfg(windows)]
pub fn dll_folder() -> Option<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW};

    const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS:       u32 = 0x00000004;
    const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 0x00000002;

    let mut hmod: HMODULE = HMODULE::default();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;

    let addr = dll_folder as *const u16;
    unsafe { GetModuleHandleExW(flags, PCWSTR(addr), &mut hmod) }.ok()?;

    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(hmod), &mut buf) };
    if len == 0 { return None; }

    let full = String::from_utf16_lossy(&buf[..len as usize]);
    Path::new(&full).parent().map(Path::to_path_buf)
}

#[cfg(not(windows))]
pub fn dll_folder() -> Option<PathBuf> {
    None
}
