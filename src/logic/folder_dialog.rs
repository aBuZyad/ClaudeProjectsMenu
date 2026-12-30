//! The standard Windows windows for choosing a folder or a file, used by Settings.

use std::path::PathBuf;

/// Returns the chosen folder, or `None` if the user cancelled. The calling thread
/// must have COM initialized (the Settings window's thread has).
#[cfg(windows)]
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    pick(title, None)
}

/// Same for an existing file. `patterns` is like `*.png;*.ico`, `kind` describes it.
#[cfg(windows)]
pub fn pick_file(title: &str, kind: &str, patterns: &str) -> Option<PathBuf> {
    pick(title, Some((kind, patterns)))
}

#[cfg(windows)]
fn pick(title: &str, file: Option<(&str, &str)>) -> Option<PathBuf> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };
    // SAFETY: plain COM calls; the filter's strings live until the end of the function,
    // and the returned string is freed after it is copied.
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let filter = file.map(|(kind, patterns)| (HSTRING::from(kind), HSTRING::from(patterns)));
        let mode = if filter.is_some() { FOS_FILEMUSTEXIST } else { FOS_PICKFOLDERS };
        dialog.SetOptions(dialog.GetOptions().ok()? | mode | FOS_FORCEFILESYSTEM).ok()?;
        if let Some((kind, patterns)) = &filter {
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(kind.as_ptr()), pszSpec: PCWSTR(patterns.as_ptr()),
            }]).ok()?;
        }
        dialog.SetTitle(&HSTRING::from(title)).ok()?;
        dialog.Show(None).ok()?;
        let name = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}
