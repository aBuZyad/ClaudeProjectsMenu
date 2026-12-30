//! Windows Terminal Fragment Extensions — one JSON file per project or tool, each
//! advertising a hidden profile with a fixed `tabTitle` and
//! `suppressApplicationTitle: true`.
//!
//! # Why fragments
//!
//! WT's CLI has no `rename-tab` subcommand. The eight subcommands
//! (`new-tab`, `split-pane`, `move-pane`, `focus-tab`, `move-focus`,
//! `swap-pane`, `focus-pane`, `x-save`) are enumerated in
//! microsoft/terminal `AppCommandlineArgs.cpp`. `--title` and
//! `--suppressApplicationTitle` are CLI options, and they're dropped on
//! settings reload (microsoft/terminal#19493). There is no external path to
//! `Tab::_runtimeTabText` either; it's mutated only by in-process action
//! handlers.
//!
//! The only mechanism that is both (a) externally writable and (b) survives
//! OSC 0/1/2 emissions from apps like Claude Code is a *profile-level*
//! `suppressApplicationTitle` plus a fixed `tabTitle`. Profile settings come
//! from files, not CLI args, so #19493 doesn't apply.
//!
//! Fragment extensions live at
//! `%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\<source>\*.json` and
//! are merged into WT's settings every time `CascadiaSettings::LoadAll`
//! runs (which fully rescans fragments — see
//! `CascadiaSettingsSerialization.cpp:1270`). They're discovered without
//! modifying the user's own `settings.json`.
//!
//! # MSIX caveat — why this module is called from the launcher, not the DLL
//!
//! The shell-extension DLL runs inside an MSIX container. Writes from there to
//! `%LOCALAPPDATA%\Microsoft\…` get silently redirected into the per-package
//! LocalCache (see
//! <https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes#appdata-operations-on-windows-10-version-1903-and-later>).
//! WT only reads fragments at the real path, so the write is effectively lost.
//!
//! The DLL spawns `claude-projects-menu-launcher.exe` with
//! `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY = BREAKAWAY_ENABLE_PROCESS_TREE`,
//! which is Microsoft's documented way to spawn an unpackaged child. The
//! launcher calls into this module from a process with no package identity,
//! and the fragment write lands in the real `%LOCALAPPDATA%` path.
//!
//! # Hot-reload caveat
//!
//! WT does NOT watch the Fragments directory. Its filesystem watcher is
//! created non-recursively on the `settings.json` parent folder and filters
//! events by filename == `settings.json` (terminal `AppLogic.cpp:303-337`).
//! So a running WT instance will not pick up a newly written fragment until
//! `settings.json` changes. We solve this by setting its modification time after
//! writing a fragment, without touching its content — that triggers the
//! 100 ms-throttled reload, which in turn re-scans fragments.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::terminal::push_quoted;
use super::{files, json};

/// Identifier folder under `Fragments\`. WT requires *some* per-source
/// subfolder; the name is not user-visible.
pub const FRAGMENT_SOURCE: &str = "ClaudeProjects";

/// `%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\ClaudeProjects`.
pub fn fragments_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|v| {
        PathBuf::from(v)
            .join("Microsoft")
            .join("Windows Terminal")
            .join("Fragments")
            .join(FRAGMENT_SOURCE)
    })
}

/// WT's own `settings.json` locations (stable store + unpackaged fallback).
/// First existing path wins.
fn wt_settings_candidates() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if let Some(lad) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(lad);
        v.push(base.join("Packages")
            .join("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
            .join("LocalState").join("settings.json"));
        v.push(base.join("Packages")
            .join("Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe")
            .join("LocalState").join("settings.json"));
        // Unpackaged (portable) install — rare but documented.
        v.push(base.join("Microsoft").join("Windows Terminal").join("settings.json"));
    }
    v
}

fn wt_settings_path() -> Option<PathBuf> {
    wt_settings_candidates().into_iter().find(|p| p.is_file())
}

/// Deterministic GUID from a canonical path. Same path → same GUID across
/// runs. UUID v5-style 128-bit hash (two salted FNV-1a-64 halves); not
/// cryptographic, but collision probability is negligible for <10k paths.
pub fn guid_for_path(path: &Path) -> String {
    let canon = path.to_string_lossy().to_ascii_lowercase();
    let h1 = fnv1a64(canon.as_bytes(), 0xcbf2_9ce4_8422_2325);
    let h2 = fnv1a64(canon.as_bytes(), 0x9ae1_6a3b_2f90_404f);
    format!(
        "{{{:08x}-{:04x}-{:04x}-{:04x}-{:012x}}}",
        ((h1 >> 32) & 0xffff_ffff) as u32,
        ((h1 >> 16) & 0xffff) as u16,
        ( h1        & 0xffff) as u16,
        ((h2 >> 48) & 0xffff) as u16,
        ( h2        & 0xffff_ffff_ffff) as u64,
    )
}

/// A tool belongs to no folder. No absolute path looks like this, so it cannot get the
/// GUID of a project.
fn guid_for_tool(name: &str) -> String {
    guid_for_path(Path::new(&format!("tool:{name}")))
}

pub fn fnv1a64(data: &[u8], seed: u64) -> u64 {
    const FNV_PRIME: u64 = 0x100_0000_01b3;
    let mut h = seed;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

fn fragment_file_for(guid: &str) -> Option<PathBuf> {
    let bare = guid.trim_matches(|c| c == '{' || c == '}');
    fragments_dir().map(|d| d.join(format!("{}.json", bare)))
}

/// Write/update the fragment for this project. Idempotent: if the file
/// already contains the expected bytes, it's left untouched (no WT reload
/// needed). Returns `(guid, changed)`.
pub fn ensure(name: &str, path: &Path, color: &str, command: &str, icon: Option<&Path>) -> io::Result<(String, bool)> {
    write(guid_for_path(path), name, path, color, command, icon)
}

/// Same for a tool. Its tab starts in the user's own folder.
pub fn ensure_tool(name: &str, color: &str, command: &str) -> io::Result<(String, bool)> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).filter(|p| p.is_dir()).ok_or(io::ErrorKind::NotFound)?;
    write(guid_for_tool(name), name, &home, color, command, None)
}

fn write(guid: String, name: &str, path: &Path, color: &str, command: &str, icon: Option<&Path>) -> io::Result<(String, bool)> {
    let file = fragment_file_for(&guid).ok_or(io::ErrorKind::NotFound)?;
    let expected = build_fragment_json(&guid, name, path, color, &commandline(detect_shell(), command), icon);
    if fs::read_to_string(&file).is_ok_and(|existing| existing == expected) {
        return Ok((guid, false));
    }
    files::write_atomic(&file, expected.as_bytes())?;
    Ok((guid, true))
}

/// Fragments whose project folder is gone. A folder on a drive that is not
/// connected right now does not count as gone.
pub fn stale_fragments() -> Vec<PathBuf> {
    fragments_dir().map(|d| stale_in(&d)).unwrap_or_default()
}

fn stale_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries.flatten()
        .map(|e| e.path())
        .filter(|file| {
            let Some(Owner::Project(p)) = owner_of(file) else { return false };
            let drive_present = p.ancestors().last().is_some_and(Path::is_dir);
            // `try_exists`, so "access denied" is not mistaken for "gone".
            drive_present && matches!(p.try_exists(), Ok(false))
        })
        .collect()
}

enum Owner { Project(PathBuf), Tool(String) }

/// What a fragment is for, or `None` if we did not write the file: ours are named
/// after the GUID of the folder or the tool they contain.
fn owner_of(file: &Path) -> Option<Owner> {
    let root = json::parse(&fs::read_to_string(file).ok()?).ok()?;
    let profile = root.get("profiles")?.as_array()?.first()?;
    let text = |key: &str| profile.get(key).and_then(json::Value::as_str);
    let is_file_of = |guid: &str| fragment_file_for(guid).is_some_and(|f| f.file_name() == file.file_name());
    let dir = PathBuf::from(text("startingDirectory")?);
    if dir.is_absolute() && is_file_of(&guid_for_path(&dir)) { return Some(Owner::Project(dir)); }
    text("name").filter(|n| is_file_of(&guid_for_tool(n))).map(|n| Owner::Tool(n.into()))
}

/// Deletes the fragments of tools that are not in `names`. Returns whether one was
/// deleted, and whether all could be.
pub fn prune_tools(names: &[&str]) -> (bool, bool) {
    fragments_dir().map_or((false, true), |d| prune_tools_in(&d, names))
}

fn prune_tools_in(dir: &Path, names: &[&str]) -> (bool, bool) {
    let Ok(entries) = fs::read_dir(dir) else { return (false, true) };
    let results: Vec<bool> = entries.flatten()
        .map(|e| e.path())
        .filter(|f| matches!(owner_of(f), Some(Owner::Tool(n)) if !names.contains(&n.as_str())))
        .map(|f| fs::remove_file(f).is_ok())
        .collect();
    (results.contains(&true), !results.contains(&false))
}

/// Deletes every stale fragment and makes WT reload if any was removed. Must run
/// in the launcher, which has no package identity (see the MSIX caveat above).
/// Returns `false` if a file could not be deleted.
pub fn prune_stale() -> bool {
    let results: Vec<bool> = stale_fragments().iter()
        .map(|f| fs::remove_file(f).is_ok())
        .collect();
    if results.contains(&true) { touch_wt_settings(); }
    !results.contains(&false)
}

/// Deletes every fragment we wrote, for uninstalling. Files we did not write stay.
/// Returns `false` if a file could not be deleted.
pub fn remove_all() -> bool {
    let Some(dir) = fragments_dir() else { return true };
    let ok = remove_ours(&dir);
    touch_wt_settings();
    ok
}

fn remove_ours(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else { return true };
    let results: Vec<bool> = entries.flatten()
        .map(|e| e.path())
        .filter(|f| owner_of(f).is_some())
        .map(|f| fs::remove_file(f).is_ok())
        .collect();
    let _ = fs::remove_dir(dir); // succeeds only if nothing is left
    !results.contains(&false)
}

/// Sets the modification time of `settings.json` to now, so WT's watcher
/// (`AppLogic::_RegisterSettingsChange` → `ReloadSettingsThrottled`) fires
/// and fragments get re-scanned. No-op if we can't find the file.
pub fn touch_wt_settings() {
    if let Some(p) = wt_settings_path() { let _ = touch(&p); }
}

/// Opens the file for its attributes only: its content cannot be changed by us,
/// not even by accident.
#[cfg(windows)]
fn touch(file: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    fs::OpenOptions::new().access_mode(FILE_WRITE_ATTRIBUTES).open(file)?
        .set_modified(std::time::SystemTime::now())
}

/// Full path of PowerShell 7 (`pwsh.exe`), or of Windows PowerShell 5.1 if it is not
/// installed. A bare name could pick up a file planted in some other folder.
/// Cached for the lifetime of the process.
pub fn detect_shell() -> &'static Path {
    static CACHE: OnceLock<PathBuf> = OnceLock::new();
    CACHE.get_or_init(|| {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("pwsh.exe"))
            // Not `is_file`: the Store version is an alias that cannot be followed.
            .find(|exe| fs::symlink_metadata(exe).is_ok_and(|m| !m.is_dir()))
            .unwrap_or_else(|| {
                let windir = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
                PathBuf::from(windir).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
            })
    })
}

/// The shell, staying open after it has run `command` (if any). The user's
/// PowerShell profile is loaded, so shortcuts defined there work.
fn commandline(shell: &Path, command: &str) -> String {
    let mut line = String::new();
    push_quoted(&mut line, &shell.to_string_lossy());
    let command = command.split(['\r', '\n']).collect::<Vec<_>>().join(" ");
    if !command.trim().is_empty() {
        line.push_str(" -NoExit -Command ");
        push_quoted(&mut line, command.trim());
    }
    line
}

fn build_fragment_json(guid: &str, name: &str, path: &Path, color: &str, commandline: &str, icon: Option<&Path>) -> String {
    // WT's fragment-loader treats `updates` and `guid` as MUTUALLY EXCLUSIVE
    // directives:
    //   * `guid` only   → register a brand-new profile (our case — use this)
    //   * `updates` only → merge these keys into an EXISTING profile with that GUID
    //
    // Early v1.1.0 fragments set both to the same value, which made WT look
    // for an existing profile with our GUID, fail to find it, and silently
    // skip the fragment entirely. `wt.exe --profile {guid}` then fell back
    // to the default profile (no title, no color, no starting directory).
    //
    // Source: https://learn.microsoft.com/en-us/windows/terminal/json-fragment-extensions
    // Terminal accepts a full path on a local drive here, and no network path.
    let icon = icon.map(|f| format!("      \"icon\": {},\n", json::quote(&f.display().to_string()))).unwrap_or_default();
    format!(
"{{\n  \"profiles\": [\n    {{\n      \"guid\": \"{guid}\",\n      \"name\": {name},\n      \"tabTitle\": {name},\n      \"suppressApplicationTitle\": true,\n      \"tabColor\": {color},\n      \"startingDirectory\": {path},\n      \"commandline\": {commandline},\n{icon}      \"elevate\": false,\n      \"hidden\": true\n    }}\n  ]\n}}\n",
        name  = json::quote(name),
        color = json::quote(color),
        path  = json::quote(&path.display().to_string()),
        commandline = json::quote(commandline),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;

    #[test]
    fn uninstall_deletes_only_our_fragments() {
        let t = TestDir::new("remove_fragments");
        let frags = t.mkdir("frags");
        let guid = guid_for_path(t.path());
        let ours = frags.join(format!("{}.json", guid.trim_matches(['{', '}'])));
        fs::write(&ours, build_fragment_json(&guid, "n", t.path(), "#FFFFFF", "sh", None)).unwrap();
        let other = frags.join("someone-else.json");
        fs::write(&other, "{}").unwrap();
        assert!(remove_ours(&frags));
        assert!(!ours.exists() && other.exists());
    }

    #[test]
    fn tools_are_kept_apart_from_projects() {
        let t = TestDir::new("tool_fragments");
        let frags = t.mkdir("frags");
        let write = |guid: String, name: &str| {
            let f = frags.join(format!("{}.json", guid.trim_matches(['{', '}'])));
            fs::write(&f, build_fragment_json(&guid, name, t.path(), "#FFFFFF", "sh", None)).unwrap();
            f
        };
        let project = write(guid_for_path(t.path()), "My IP"); // same folder, same name
        let (kept, old) = (write(guid_for_tool("My IP"), "My IP"), write(guid_for_tool("Old"), "Old"));
        assert_eq!(prune_tools_in(&frags, &["My IP"]), (true, true));
        assert!(project.exists() && kept.exists() && !old.exists());
        assert!(stale_in(&frags).is_empty());
        assert!(remove_ours(&frags));
        assert!(!project.exists() && !kept.exists());
    }

    #[test]
    fn only_our_fragments_with_a_missing_folder_are_stale() {
        let t = TestDir::new("stale_fragments");
        let frags = t.mkdir("frags");
        let write = |file_guid: &str, dir: &Path| {
            let f = frags.join(format!("{}.json", file_guid.trim_matches(['{', '}'])));
            fs::write(&f, build_fragment_json(file_guid, "n", dir, "#FFFFFF", "sh", None)).unwrap();
            f
        };
        let gone = t.path().join("gone \u{645}\u{634}\u{631}\u{648}\u{639}");
        let stale = write(&guid_for_path(&gone), &gone);

        let live = t.mkdir("live");
        write(&guid_for_path(&live), &live);
        // Not ours: the file name does not match the folder's GUID.
        write("{00000000-0000-0000-0000-000000000000}", &gone);
        fs::write(frags.join("broken.json"), "{").unwrap();
        // Drive not connected.
        if let Some(root) = (b'A'..=b'Z').map(|l| PathBuf::from(format!("{}:\\", l as char))).find(|r| !r.is_dir()) {
            let p = root.join("project");
            write(&guid_for_path(&p), &p);
        }

        assert_eq!(stale_in(&frags), [stale]);
        assert!(stale_in(&t.path().join("no such folder")).is_empty());
    }

    #[test]
    fn guid_is_stable_and_case_insensitive() {
        let a = guid_for_path(Path::new(r"C:\Users\X\Desktop\TEST"));
        let b = guid_for_path(Path::new(r"C:\users\x\desktop\test"));
        assert_eq!(a, b);
    }

    #[test]
    fn guid_is_distinct_for_distinct_paths() {
        let a = guid_for_path(Path::new(r"C:\a"));
        let b = guid_for_path(Path::new(r"C:\b"));
        assert_ne!(a, b);
    }

    #[test]
    fn guid_has_uuid_shape() {
        let g = guid_for_path(Path::new("foo"));
        // {8-4-4-4-12}
        assert!(g.starts_with('{') && g.ends_with('}'));
        let parts: Vec<&str> = g.trim_matches(|c| c == '{' || c == '}').split('-').collect();
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[0].len(), 8);
        assert_eq!(parts[1].len(), 4);
        assert_eq!(parts[2].len(), 4);
        assert_eq!(parts[3].len(), 4);
        assert_eq!(parts[4].len(), 12);
    }

    #[test]
    fn commandline_runs_the_command_and_stays_open() {
        let sh = Path::new(r"C:\Program Files\pwsh.exe");
        assert_eq!(commandline(sh, " \n "), r#""C:\Program Files\pwsh.exe""#);
        assert_eq!(commandline(sh, "mycmd"), r#""C:\Program Files\pwsh.exe" -NoExit -Command "mycmd""#);
        assert_eq!(
            commandline(Path::new("sh"), "claude \"a b\"\r\nx"),
            r#""sh" -NoExit -Command "claude \"a b\"  x""#,
        );
    }

    /// Regression: this file belongs to Windows Terminal and used to be rewritten.
    #[test]
    fn touching_changes_the_time_and_not_the_content() {
        let t = TestDir::new("touch");
        let f = t.path().join("settings.json");
        fs::write(&f, "content").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        fs::OpenOptions::new().write(true).open(&f).unwrap().set_modified(old).unwrap();
        // Works even while another program is writing the file.
        let _busy = fs::OpenOptions::new().append(true).open(&f).unwrap();
        touch(&f).unwrap();
        assert!(fs::metadata(&f).unwrap().modified().unwrap() > old + std::time::Duration::from_secs(3000));
        assert_eq!(fs::read(&f).unwrap(), b"content");
    }

    #[test]
    fn fragment_json_contains_required_fields() {
        let json = build_fragment_json(
            "{00000000-0000-0000-0000-000000000000}",
            "TEST",
            Path::new(r"C:\Users\X\TEST"),
            "#A3BE8C",
            r#""C:\sh.exe" -Command "x""#,
            None,
        );
        assert_eq!(
            json::parse(&json).unwrap().get("profiles").unwrap().as_array().unwrap()[0].get("commandline").unwrap().as_str(),
            Some(r#""C:\sh.exe" -Command "x""#),
        );
        assert!(json.contains("\"tabTitle\": \"TEST\""));
        assert!(json.contains("\"suppressApplicationTitle\": true"));
        assert!(json.contains("\"tabColor\": \"#A3BE8C\""));
        assert!(json.contains("\"elevate\": false"));
        assert!(json.contains("\"hidden\": true"));
        assert!(json.contains("\"guid\": \"{00000000-0000-0000-0000-000000000000}\""));
        // `updates` must NOT appear — see the comment in build_fragment_json.
        assert!(!json.contains("\"updates\""));
        // Without a chosen icon Terminal keeps its usual one.
        assert!(!json.contains("\"icon\""));
    }

    #[test]
    fn a_chosen_icon_is_written_as_a_full_path() {
        let file = Path::new(r"C:\my icons\a.ico");
        let text = build_fragment_json("{0}", "n", Path::new(r"C:\n"), "#FFFFFF", "sh", Some(file));
        let root = json::parse(&text).unwrap();
        let profile = &root.get("profiles").unwrap().as_array().unwrap()[0];
        assert_eq!(profile.get("icon").unwrap().as_str(), file.to_str());
        assert_eq!(profile.get("hidden").unwrap().as_bool(), Some(true));
    }

    #[test]
    fn detected_shell_is_a_full_path() {
        assert!(detect_shell().is_absolute());
        assert!(fs::symlink_metadata(detect_shell()).is_ok());
    }
}
