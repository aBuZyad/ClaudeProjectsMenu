//! Tells the user when something failed, and keeps a small record of it.

use std::fs;
use std::path::{Path, PathBuf};

use super::files;

const TITLE: &str = "Claude Projects";
/// Older text is dropped once the file grows past this.
const MAX_LOG_BYTES: usize = 64 * 1024;

pub fn error_log(data_dir: &Path) -> PathBuf {
    data_dir.join("errors.txt")
}

/// Adds one entry to the error log. The log is a convenience: if it cannot be
/// written there is nothing better to do, and the message box still appears.
pub fn log_error(data_dir: &Path, text: &str) {
    let file = error_log(data_dir);
    let old = fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let entry = format!("[{}] {}\r\n", local_time(), text.replace('\n', " "));
    let _ = files::write_atomic(&file, append_capped(&old, &entry, MAX_LOG_BYTES).as_bytes());
}

/// `old` + `entry`, dropping whole lines from the start to stay within `max`.
fn append_capped(old: &str, entry: &str, max: usize) -> String {
    let mut text = format!("{old}{entry}");
    while text.len() > max {
        match text.find('\n') {
            Some(i) if i + 1 < text.len() => { text.drain(..=i); }
            _ => break,
        }
    }
    text
}

#[cfg(windows)]
fn local_time() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Shows an error box and waits until it is closed.
#[cfg(windows)]
pub fn show_error(text: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND};
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let (text, title) = (wide(text), wide(TITLE));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe {
        MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;

    #[test]
    fn log_keeps_the_newest_lines() {
        assert_eq!(append_capped("a\r\nb\r\n", "c\r\n", 6), "b\r\nc\r\n");
        assert_eq!(append_capped("", "longer than max\r\n", 3), "longer than max\r\n");
    }

    #[test]
    fn log_entry_is_one_line() {
        let t = TestDir::new("log");
        log_error(t.path(), "first\nsecond");
        log_error(t.path(), "third");
        let text = fs::read_to_string(error_log(t.path())).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("first second") && text.ends_with("third\r\n"));
    }
}
