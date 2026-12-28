//! Where this package keeps its own data.
//!
//! Windows redirects a packaged process's writes under `%LOCALAPPDATA%` to
//! `Packages\<family>\LocalCache\Local`. Programs outside the package (Explorer,
//! our launcher) do not see that redirection, so we always use the real location.

use std::path::PathBuf;

/// `%LOCALAPPDATA%\Packages\<family>\LocalCache`; `None` outside the package.
#[cfg(windows)]
pub fn local_cache() -> Option<PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;

    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    // SAFETY: `len` is the capacity of `buf`; on success it includes the NUL.
    let rc = unsafe { GetCurrentPackageFamilyName(&mut len, Some(PWSTR(buf.as_mut_ptr()))) };
    if rc.0 != 0 || len < 2 { return None; }
    let family = String::from_utf16(&buf[..len as usize - 1]).ok()?;
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    Some(local.join("Packages").join(family).join("LocalCache"))
}

#[cfg(not(windows))]
pub fn local_cache() -> Option<PathBuf> { None }
