//! `claude-projects-menu-launcher.exe` — unpackaged helper.
//!
//! # Why this binary exists
//!
//! The shell-extension DLL lives inside an MSIX package. When the DLL tries to
//! write to `%LOCALAPPDATA%\Microsoft\Windows Terminal\Fragments\...` Windows
//! transparently redirects the write into the per-package LocalCache path (see
//! `Local\Microsoft` in the redirection table at
//! <https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes#appdata-operations-on-windows-10-version-1903-and-later>).
//! Windows Terminal never reads from that per-package path — it only honors
//! fragments at the real `%LOCALAPPDATA%` location — so the profile is never
//! discovered and `wt.exe --profile {guid}` silently falls back to the default
//! profile (no title, no color).
//!
//! The DLL spawns this launcher via `CreateProcessW` with
//! `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY =
//! PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE`. That attribute
//! is Microsoft's documented escape hatch for a packaged parent to spawn an
//! unpackaged child. The launcher then runs *without* package identity, so its
//! file writes go to the real path and WT picks them up on reload.
//!
//! # CLI
//!
//! ```text
//! claude-projects-menu-launcher.exe --mode project
//!     --path <dir> --name <tab-title> --color <#RRGGBB>
//!     [--command <text>]                 # run this in the new tab
//!     [--icon <file>]                    # show this icon on the tab
//!     [--window <id>]                    # pass "-w <id>" to wt.exe
//!     [--data <dir>]                     # record errors here
//!
//! claude-projects-menu-launcher.exe --mode tool
//!     --name <tab-title> --color <#RRGGBB> --command <text> [--window <id>] [--data <dir>]
//!
//! claude-projects-menu-launcher.exe --mode sync --data <dir>
//!     # write the fragments of all projects and tools from the settings in <dir>
//!
//! claude-projects-menu-launcher.exe --mode prune
//!     # delete fragments whose project folder is gone (Settings UI button)
//!
//! claude-projects-menu-launcher.exe --mode check-update --data <dir>
//!     # ask GitHub for the newest version now (Settings UI button)
//! ```
//!
//! Exit codes: 0 done, 2 bad arguments, 3 nothing opened, 5 some files failed,
//! 6 no answer from GitHub.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod update_check;

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use claude_projects_menu::logic::{config, discovery, notice, wt_fragment};

const SOME_FAILED: u8 = 5;
const NO_ANSWER: u8 = 6;

fn main() -> ExitCode {
    let Some(args) = Args::parse(std::env::args_os().skip(1)) else { return ExitCode::from(2) };
    let data = args.path("--data");
    match args.text("--mode").as_deref() {
        Some("project") => {
            let (Some(path), Some(name), Some(color)) =
                (args.path("--path"), args.text("--name"), args.text("--color")) else { return ExitCode::from(2) };
            let command = args.text("--command").unwrap_or_default();
            let icon = args.path("--icon");
            let fragment = || wt_fragment::ensure(&name, &path, &color, &command, icon.as_deref());
            finish(open_project(&name, &path, fragment, args.text("--window").as_deref()), data.as_deref())
        }
        Some("tool") => {
            let (Some(name), Some(color), Some(command)) =
                (args.text("--name"), args.text("--color"), args.text("--command")) else { return ExitCode::from(2) };
            finish(open(&name, wt_fragment::ensure_tool(&name, &color, &command), args.text("--window").as_deref()), data.as_deref())
        }
        Some("sync") => match data {
            Some(dir) => done(sync(&dir)),
            None => ExitCode::from(2),
        },
        Some("check-update") => match data {
            Some(dir) if update_check::run(&dir) => ExitCode::SUCCESS,
            Some(_) => ExitCode::from(NO_ANSWER),
            None => ExitCode::from(2),
        },
        Some("prune") => done(wt_fragment::prune_stale()),
        _ => ExitCode::from(2),
    }
}

/// The end of opening a tab: an error is shown, success leaves time for the update check.
fn finish(opened: Result<(), String>, data: Option<&Path>) -> ExitCode {
    match opened {
        Ok(()) => {
            // The tab is open and nobody waits for this process any more.
            if let Some(dir) = data { update_check::run_if_due(dir); }
            ExitCode::SUCCESS
        }
        Err(text) => {
            if let Some(dir) = data { notice::log_error(dir, &text); }
            notice::show_error(&text);
            ExitCode::from(3)
        }
    }
}

fn done(all_ok: bool) -> ExitCode {
    if all_ok { ExitCode::SUCCESS } else { ExitCode::from(SOME_FAILED) }
}

/// `--flag value` pairs.
struct Args(HashMap<String, OsString>);

impl Args {
    fn parse(mut raw: impl Iterator<Item = OsString>) -> Option<Self> {
        const KNOWN: [&str; 8] = ["--mode", "--path", "--name", "--color", "--command", "--icon", "--window", "--data"];
        let mut map = HashMap::new();
        while let Some(flag) = raw.next() {
            let flag = flag.into_string().ok().filter(|f| KNOWN.contains(&f.as_str()))?;
            map.insert(flag, raw.next()?);
        }
        Some(Self(map))
    }
    fn text(&self, flag: &str) -> Option<String> {
        self.0.get(flag).map(|v| v.to_string_lossy().into_owned())
    }
    fn path(&self, flag: &str) -> Option<PathBuf> {
        self.0.get(flag).map(PathBuf::from)
    }
}

/// `Err` is a message for the user.
fn open_project(
    name: &str, path: &Path, write_fragment: impl FnOnce() -> std::io::Result<(String, bool)>, window: Option<&str>,
) -> Result<(), String> {
    if !path.is_dir() {
        return Err(format!(
            "The folder of \u{201c}{name}\u{201d} was not found:\n{}\n\nIt may have been moved, renamed or deleted, or its drive is not connected.",
            path.display(),
        ));
    }

    // 1. Write/update fragment at the REAL %LOCALAPPDATA% path. Because THIS
    //    process has no package identity (BREAKAWAY'd from the DLL's MSIX
    //    container), the write lands where WT can actually read it.
    open(name, write_fragment(), window)
}

/// Opens a tab with the fragment that was just written.
fn open(name: &str, fragment: std::io::Result<(String, bool)>, window: Option<&str>) -> Result<(), String> {
    let (guid, changed) = fragment
        .map_err(|e| format!("The tab settings of \u{201c}{name}\u{201d} could not be saved.\n\n{e}"))?;

    // 2. Poke settings.json so WT's mtime watcher fires and re-scans fragments.
    //    Only needed if we actually changed the fragment on disk.
    if changed {
        wt_fragment::touch_wt_settings();
        // WT's settings reload is throttled at 100 ms. 250 ms is comfortably
        // above that without being perceptible after a user click.
        std::thread::sleep(Duration::from_millis(250));
    }

    // 3. Launch wt.exe with the profile GUID. No --title or --tabColor — those
    //    are defined inside the fragment, which is the whole point.
    let mut cmd = Command::new("wt.exe");
    if let Some(id) = window.filter(|w| !w.is_empty()) { cmd.arg("-w").arg(id); }
    cmd.arg("new-tab").arg("--profile").arg(&guid);
    spawn_detached(cmd).map(drop).map_err(|e| match e.kind() {
        ErrorKind::NotFound => "Windows Terminal is not installed.\n\nInstall it from the Microsoft Store, then try again.".into(),
        _ => format!("Windows Terminal could not be started.\n\n{e}"),
    })
}

/// Writes the fragment of every visible project and tool, so that opening one later needs no
/// wait. Returns `false` if the settings or a file could not be used.
fn sync(data_dir: &Path) -> bool {
    let cfg = match config::load_from(Some(data_dir), None) {
        Ok(cfg) => cfg,
        Err(e) => {
            notice::log_error(data_dir, &format!("Settings could not be read: {e}"));
            return false;
        }
    };
    let (mut any_changed, mut all_ok) = (false, true);
    for p in discovery::discover_all(&cfg).iter().filter(|p| !p.hidden) {
        match wt_fragment::ensure(&p.name, &p.path, &p.color, &p.command, p.icon.as_deref()) {
            Ok((_, changed)) => any_changed |= changed,
            Err(e) => {
                notice::log_error(data_dir, &format!("Tab settings of {} could not be saved: {e}", p.name));
                all_ok = false;
            }
        }
    }
    let tools: Vec<_> = cfg.menu_tools().collect();
    for t in &tools {
        match wt_fragment::ensure_tool(t.name.trim(), &t.color, &t.command) {
            Ok((_, changed)) => any_changed |= changed,
            Err(e) => {
                notice::log_error(data_dir, &format!("Tab settings of {} could not be saved: {e}", t.name));
                all_ok = false;
            }
        }
    }
    let names: Vec<&str> = tools.iter().map(|t| t.name.trim()).collect();
    let (removed, all_removed) = wt_fragment::prune_tools(&names);
    any_changed |= removed;
    all_ok &= all_removed;
    if any_changed { wt_fragment::touch_wt_settings(); }
    all_ok
}

#[cfg(windows)]
fn spawn_detached(mut cmd: Command) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    cmd.spawn()
}

#[cfg(not(windows))]
fn spawn_detached(mut cmd: Command) -> std::io::Result<std::process::Child> {
    cmd.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Args> { Args::parse(args.iter().map(OsString::from)) }

    #[test]
    fn arguments_are_pairs_of_known_flags() {
        let a = parse(&["--mode", "project", "--command", "--mode", "--path", r"C:\a b"]).unwrap();
        assert_eq!(a.text("--command").as_deref(), Some("--mode"));
        assert_eq!(a.path("--path"), Some(PathBuf::from(r"C:\a b")));
        assert!(parse(&["--mode"]).is_none());
        assert!(parse(&["--unknown", "x"]).is_none());
    }

    #[test]
    fn missing_folder_is_explained_and_nothing_is_opened() {
        let e = open_project("Demo", Path::new(r"C:\no-such-folder-123"), || panic!("must not be written"), None).unwrap_err();
        assert!(e.contains("Demo") && e.contains(r"C:\no-such-folder-123"));
    }
}
