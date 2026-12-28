//! Auto-exclusion: runtime-computed list of paths that are valid folders but are
//! never meaningful "projects" (user home, drive roots, system directories,
//! standard user subfolders like Desktop/Documents/etc.).
//!
//! By deriving this list from environment variables at runtime, we stay correct
//! across user accounts, custom `USERPROFILE` redirections, and disk layouts —
//! no hard-coded paths, no manual user maintenance.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Returns a set of normalized absolute paths (no trailing separator) that
/// should never be exposed as discovered projects.
pub fn excluded_paths() -> HashSet<PathBuf> {
    let mut set: HashSet<PathBuf> = HashSet::new();

    for env_var in [
        "USERPROFILE",
        "PUBLIC",
        "APPDATA",
        "LOCALAPPDATA",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "SystemRoot",
        "SystemDrive",
    ] {
        if let Ok(v) = std::env::var(env_var) {
            if !v.is_empty() {
                set.insert(normalize(Path::new(&v)));
            }
        }
    }

    // Every drive root. Whether a drive exists is not checked: asking about a
    // disconnected network drive could stall the menu.
    for letter in b'A'..=b'Z' {
        set.insert(PathBuf::from(format!("{}:\\", letter as char)));
    }

    // Common user subfolders under %USERPROFILE%.
    if let Ok(home) = std::env::var("USERPROFILE") {
        let hp = PathBuf::from(home);
        for sub in ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music", "OneDrive"] {
            set.insert(normalize(&hp.join(sub)));
        }
    }

    set
}

/// Returns `true` if `path` is one of the auto-excluded paths. Uses case-insensitive
/// equality (Windows-style) on the full path.
pub fn is_excluded(path: &Path, set: &HashSet<PathBuf>) -> bool {
    let n = normalize(path);
    // Case-insensitive containment check.
    for ex in set {
        if paths_equal_ci(&n, ex) { return true; }
    }
    false
}

/// Temp folders. Tools (Claude Code included) run short-lived sessions there, and
/// those must not show up as projects.
pub fn temp_roots() -> Vec<PathBuf> {
    let mut roots = vec![normalize(&std::env::temp_dir())];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Temp"));
    }
    // A TEMP set to a drive root would hide every project on that drive.
    roots.retain(|r| r.parent().is_some());
    roots
}

/// `true` if `path` is one of `roots` or inside one (case-insensitive).
pub fn is_under(path: &Path, roots: &[PathBuf]) -> bool {
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let path = lower(path);
    roots.iter().any(|r| path.starts_with(lower(r)))
}

/// `true` for `\\server\...` paths and mapped network drives. Checking whether such a
/// folder exists can take many seconds when the other computer is off.
#[cfg(windows)]
pub fn is_on_network(path: &Path) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_REMOTE: u32 = 4;

    let text = path.to_string_lossy();
    if text.starts_with(r"\\") { return !text.starts_with(r"\\?\") && !text.starts_with(r"\\.\"); }
    let b = text.as_bytes();
    if b.len() < 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' { return false; }
    let root: Vec<u16> = [b[0] as u16, b':' as u16, b'\\' as u16, 0].into();
    // SAFETY: `root` is NUL-terminated and outlives the call, which does no network access.
    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_REMOTE }
}

fn normalize(p: &Path) -> PathBuf {
    // Drop the trailing separator if present, but keep the bare "C:\" form as-is
    // (dropping it from "C:\" would leave "C:" which addresses the drive's CWD,
    // not its root — Windows gotcha).
    let s = p.to_string_lossy();
    // Special-case: if path is a pure drive root like "C:\\", keep as-is.
    if s.len() == 3 && s.as_bytes()[1] == b':' && s.as_bytes()[2] == b'\\' {
        return PathBuf::from(s.as_ref());
    }
    let trimmed = s.trim_end_matches('\\').trim_end_matches('/');
    PathBuf::from(trimmed)
}

fn paths_equal_ci(a: &Path, b: &Path) -> bool {
    let sa = a.to_string_lossy();
    let sb = b.to_string_lossy();
    sa.eq_ignore_ascii_case(&sb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_includes_user_profile_on_windows() {
        let ex = excluded_paths();
        if let Ok(p) = std::env::var("USERPROFILE") {
            assert!(ex.iter().any(|x| paths_equal_ci(x, Path::new(&p))));
        }
    }

    #[test]
    fn normalization_preserves_drive_root() {
        let p = Path::new(r"C:\");
        assert_eq!(normalize(p), PathBuf::from(r"C:\"));
    }

    #[test]
    fn normalization_strips_trailing_slash() {
        let p = Path::new(r"C:\Users\x\");
        assert_eq!(normalize(p), PathBuf::from(r"C:\Users\x"));
    }

    #[test]
    fn under_matches_whole_folder_names_only() {
        let roots = [PathBuf::from(r"C:\Users\Bob\Temp")];
        assert!(is_under(Path::new(r"c:\users\bob\temp\claude\ctest\c"), &roots));
        assert!(!is_under(Path::new(r"C:\Users\Bob\Temporary"), &roots));
        assert!(is_under(&std::env::temp_dir().join("x"), &temp_roots()));
    }

    #[test]
    fn ci_match() {
        let set: HashSet<PathBuf> = [PathBuf::from(r"C:\Users\Bob")].iter().cloned().collect();
        assert!(is_excluded(Path::new(r"c:\users\bob"), &set));
        assert!(!is_excluded(Path::new(r"C:\Users\Alice"), &set));
    }

    #[test]
    fn network_paths_are_recognized() {
        assert!(is_on_network(Path::new(r"\\server\share\x")));
        assert!(!is_on_network(&std::env::temp_dir()));
        assert!(!is_on_network(Path::new("relative")));
    }
}
