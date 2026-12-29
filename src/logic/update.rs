//! "A newer version is available."
//!
//! Only the launcher goes online (`launcher/src/update_check.rs`), at most once a day.
//! It leaves the answer in `update.json`; the menu and Settings just read that file, so
//! a slow network can never hold up the menu. Nothing is downloaded or installed: the
//! user gets a link to a page whose address is fixed here.

use std::fmt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use super::{files, json};

pub const HOST: &str = "github.com";
/// GitHub answers with a redirect to the newest release; drafts and pre-releases do not count.
pub const LATEST_PATH: &str = "/aBuZyad/Clickzy/releases/latest";
const LATEST_PAGE: &str = "https://github.com/aBuZyad/Clickzy/releases/latest";

const FILE: &str = "update.json";
const DAY: u64 = 24 * 60 * 60;
/// Wait after a failed check, e.g. while offline.
const RETRY: u64 = 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml has an X.Y.Z version")
    }

    /// Exactly `X.Y.Z`, digits only: this text comes from the network and is shown in the menu.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|p| {
            p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse::<u32>().ok()).flatten()
        });
        let version = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(Self(version))
    }

    /// From the address GitHub redirects to, `https://github.com/…/releases/tag/vX.Y.Z`.
    pub fn from_release_url(url: &str) -> Option<Self> {
        let (_, version) = url.strip_prefix("https://github.com/")?.split_once("/releases/tag/v")?;
        Self::parse(version)
    }
}

/// The path to ask next, when GitHub answers that the project was renamed or moved.
pub fn moved_to(url: &str) -> Option<&str> {
    url.strip_prefix("https://github.com").filter(|path| path.starts_with('/') && path.ends_with("/releases/latest"))
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct State {
    /// Seconds since 1970.
    next_check: u64,
    latest: Option<Version>,
}

/// A missing or damaged file means "never checked".
fn read(data_dir: &Path) -> State {
    let Some(v) = std::fs::read_to_string(data_dir.join(FILE)).ok().and_then(|t| json::parse(&t).ok()) else {
        return State::default();
    };
    State {
        next_check: v.get("nextCheck").and_then(json::Value::as_i64).and_then(|n| n.try_into().ok()).unwrap_or(0),
        latest: v.get("latest").and_then(json::Value::as_str).and_then(Version::parse),
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The newest version seen by the last successful check.
pub fn latest(data_dir: &Path) -> Option<Version> {
    read(data_dir).latest
}

/// The newest version, if it is newer than this one.
pub fn available(data_dir: &Path) -> Option<Version> {
    latest(data_dir).filter(|v| *v > Version::current())
}

pub fn is_due(data_dir: &Path) -> bool {
    due_at(read(data_dir).next_check, now())
}

/// A time too far ahead means the clock was wrong when it was written.
fn due_at(next_check: u64, now: u64) -> bool {
    now >= next_check || next_check > now + DAY
}

/// Stores the result of a check; `None` = it failed, and the last known version stays.
pub fn record(data_dir: &Path, found: Option<Version>) -> std::io::Result<()> {
    let next = now() + if found.is_some() { DAY } else { RETRY };
    let latest = found.or_else(|| latest(data_dir)).map_or("null".into(), |v| format!("\"{v}\""));
    let text = format!("{{ \"nextCheck\": {next}, \"latest\": {latest} }}\n");
    files::write_atomic(&data_dir.join(FILE), text.as_bytes())
}

/// Opens the download page in the browser. `Err` is a message for the user.
#[cfg(windows)]
pub fn open_download_page() -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let page = HSTRING::from(LATEST_PAGE);
    // SAFETY: the strings outlive the call.
    let result = unsafe { ShellExecuteW(None, w!("open"), &page, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    // Documented: a value above 32 means success.
    if result.0 as usize > 32 { return Ok(()); }
    Err(format!("The download page could not be opened. Its address is:\n{LATEST_PAGE}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;

    fn v(text: &str) -> Version { Version::parse(text).unwrap() }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(v("1.10.0") > v("1.9.9"));
        assert!(v("2.0.0") > v("1.99.99"));
        assert_eq!(v("1.5.0").to_string(), "1.5.0");
    }

    #[test]
    fn only_plain_versions_are_accepted() {
        for bad in ["", "1.5", "1.5.0.1", "1.5.0-beta", "+1.5.0", "1..0", " 1.5.0", "1.5.x", "99999999999.0.0"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn version_is_read_from_the_release_address() {
        let from = Version::from_release_url;
        assert_eq!(from("https://github.com/aBuZyad/Clickzy/releases/tag/v1.5.0"), Some(v("1.5.0")));
        assert_eq!(from("https://github.com/aBuZyad/Clickzy/releases"), None, "no release yet");
        assert_eq!(from("https://example.com/a/b/releases/tag/v9.9.9"), None);
        assert_eq!(from("http://github.com/a/b/releases/tag/v9.9.9"), None);
        assert_eq!(from("https://github.com/a/b/releases/tag/v9.9.9?x"), None);
    }

    #[test]
    fn a_renamed_project_is_followed_on_github_only() {
        assert_eq!(moved_to("https://github.com/a/new-name/releases/latest"), Some("/a/new-name/releases/latest"));
        assert_eq!(moved_to("https://github.com/a/b/releases/tag/v1.0.0"), None);
        assert_eq!(moved_to("https://github.com.example.com/a/b/releases/latest"), None);
        assert_eq!(moved_to("https://example.com/a/b/releases/latest"), None);
    }

    #[test]
    fn only_a_newer_version_is_announced() {
        let t = TestDir::new("update_newer");
        assert_eq!(available(t.path()), None, "never checked");
        for (seen, announced) in [("0.0.1", false), (env!("CARGO_PKG_VERSION"), false), ("9999.0.0", true)] {
            record(t.path(), Some(v(seen))).unwrap();
            assert_eq!(available(t.path()).is_some(), announced, "{seen}");
        }
    }

    #[test]
    fn a_failed_check_keeps_the_last_answer_and_waits() {
        let t = TestDir::new("update_failed");
        assert!(is_due(t.path()));
        record(t.path(), Some(v("9999.0.0"))).unwrap();
        record(t.path(), None).unwrap();
        assert_eq!(latest(t.path()), Some(v("9999.0.0")));
        assert!(!is_due(t.path()));
    }

    #[test]
    fn a_damaged_file_means_never_checked() {
        let t = TestDir::new("update_damaged");
        for text in ["{ \"nextCheck\": ", "[]", r#"{ "nextCheck": -5, "latest": "<b>" }"#] {
            std::fs::write(t.path().join(FILE), text).unwrap();
            assert_eq!(read(t.path()), State::default(), "{text}");
        }
    }

    #[test]
    fn a_wrong_clock_cannot_stop_the_checks() {
        assert!(!due_at(1000, 999));
        assert!(due_at(1000, 1000));
        assert!(due_at(1000 + DAY * 400, 1000));
    }
}
