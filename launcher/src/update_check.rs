//! Asks GitHub which release is the newest.
//!
//! A HEAD request to a fixed address; the answer is the address it redirects to. The
//! request carries nothing about the user or their projects. Windows' own HTTP client is
//! used, so certificates and proxies follow the settings of the computer.

use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};

use claude_projects_menu::logic::config;
use claude_projects_menu::logic::update::{self, Version};
use windows::core::{w, Error, Result, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

/// Milliseconds for each step: finding the server, connecting, sending, receiving.
const TIMEOUT: i32 = 4_000;

/// The daily check, unless the user turned it off. Being offline is not an error.
pub fn run_if_due(data_dir: &Path) {
    let wanted = config::load_from(Some(data_dir), None).is_ok_and(|c| c.check_for_updates);
    if wanted && update::is_due(data_dir) { run(data_dir); }
}

/// Returns whether GitHub gave an answer and it was stored.
pub fn run(data_dir: &Path) -> bool {
    let found = newest_release(update::LATEST_PATH);
    update::record(data_dir, found).is_ok() && found.is_some()
}

/// Follows a renamed project to its new address, a few steps at most.
fn newest_release(path: &str) -> Option<Version> {
    let mut path = path.to_string();
    for _ in 0..4 {
        let url = redirect_target(&path).ok()?;
        if let Some(version) = Version::from_release_url(&url) { return Some(version); }
        path = update::moved_to(&url)?.to_string();
    }
    None
}

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() { Err(Error::from_thread()) } else { Ok(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by WinHTTP, closed once.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn redirect_target(path: &str) -> Result<String> {
    let mut buffer = [0u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: every string and buffer outlives the call it is passed to, and the handles
    // are closed in reverse order at the end of the block.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Clickzy"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, TIMEOUT, TIMEOUT, TIMEOUT, TIMEOUT)?;
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(update::HOST), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0, w!("HEAD"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), null(), WINHTTP_FLAG_SECURE))?;
        // Stop at the redirect: its target is the answer.
        WinHttpSetOption(Some(request.0.cast_const()), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes()))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, null_mut())?;
        WinHttpQueryHeaders(
            request.0, WINHTTP_QUERY_LOCATION, PCWSTR::null(), Some(buffer.as_mut_ptr().cast()), &mut bytes, null_mut())?;
    }
    Ok(String::from_utf16_lossy(&buffer[..bytes as usize / 2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the internet; the CI workflow runs it. Any public project with releases will do.
    #[test]
    #[ignore = "needs the internet"]
    fn github_redirects_to_the_newest_release() {
        let url = redirect_target("/cli/cli/releases/latest").unwrap();
        assert!(Version::from_release_url(&url).is_some(), "{url}");
        // Renamed long ago: GitHub first redirects to the new name.
        assert!(newest_release("/zeit/next.js/releases/latest").is_some());
        assert!(redirect_target("/aBuZyad/no-such-project/releases/latest").is_err());
    }
}
