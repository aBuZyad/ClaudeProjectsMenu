//! One-file installer. Double-click it: it installs, updates or removes the tool.
//!
//! `--install` and `--remove` do the same without any window (exit code 0 = done).
//! `--trust` and `--untrust` are used by the program itself, as administrator.
#![windows_subsystem = "windows"]

mod dialog;
mod steps;
mod trust;

use dialog::{ask, wait, Icon};
use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

const INSTALL: i32 = 101;
const REMOVE: i32 = 102;
const CLOSE: i32 = 103;

fn main() {
    // DLLs loaded while running come from System32 only; build.rs does it for imported ones.
    // SAFETY: a plain call, made before anything else is loaded.
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_err() { std::process::exit(2); }
    // SAFETY: first call on this thread; undone by the end of the process.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let argument = std::env::args().nth(1);
    let result = match argument.as_deref() {
        _ if !steps::has_package() => Err("This copy of Setup has no package inside. Download it again.".into()),
        Some("--trust") => trust::add(steps::CERTIFICATE).map_err(|e| e.to_string()),
        Some("--untrust") => trust::remove(steps::CERTIFICATE).map_err(|e| e.to_string()),
        Some("--install") => steps::install(),
        Some("--remove") => steps::remove(),
        Some(_) => Err("Unknown option.".into()),
        None => window(),
    };
    if let Err(text) = result {
        if argument.is_none() { ask(Icon::Error, "Setup did not finish", &text, &[(CLOSE, "Close")]); }
        std::process::exit(1);
    }
}

fn window() -> Result<(), String> {
    let new = env!("CARGO_PKG_VERSION");
    let choice = match steps::installed() {
        None => ask(Icon::App, "Install Claude Projects Menu?",
            "It adds your Claude Code projects to the menu you get when you right-click a folder or the desktop.\n\n\
             Windows will ask for your approval once.",
            &[(INSTALL, "Install"), (CLOSE, "Cancel")]),
        Some((old, _)) if old == new => ask(Icon::App, "Claude Projects Menu is already installed",
            &format!("Version {new}. You can install it again or remove it."),
            &[(CLOSE, "Close"), (INSTALL, "Install again"), (REMOVE, "Remove")]),
        Some((old, _)) => ask(Icon::App, "Update Claude Projects Menu?",
            &format!("Version {old} is installed. This is version {new}.\n\nYour settings are kept."),
            &[(INSTALL, "Update"), (REMOVE, "Remove"), (CLOSE, "Cancel")]),
    };
    match choice {
        INSTALL => {
            wait("Installing…", "If Windows asks for approval, choose Yes.", steps::install)?;
            let mut text = "Right-click a folder or the desktop, then choose Claude Projects.".to_string();
            if !steps::has_windows_terminal() {
                text.push_str("\n\nWindows Terminal was not found, and projects open in it. Install it from the Microsoft Store.");
            }
            ask(Icon::App, "Ready to use", &text, &[(CLOSE, "Close")]);
        }
        REMOVE => {
            let sure = ask(Icon::App, "Remove Claude Projects Menu?",
                "Its settings will be deleted. Your projects are not touched.",
                &[(CLOSE, "Cancel"), (REMOVE, "Remove")]);
            if sure == REMOVE {
                wait("Removing…", "If Windows asks for approval, choose Yes.", steps::remove)?;
                ask(Icon::App, "Claude Projects Menu was removed", "", &[(CLOSE, "Close")]);
            }
        }
        _ => {}
    }
    Ok(())
}
