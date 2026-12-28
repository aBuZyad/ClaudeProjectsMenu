//! Folder-ownership check used before trusting a GUESSED path.
//!
//! On a default Windows install any local user may create folders in a drive
//! root, so "a folder with the right name exists" proves nothing. A standard
//! user cannot assign ownership to someone else, which makes the owner SID a
//! reliable signal of who planted a folder.

use std::path::Path;

/// `true` when `path` is owned by the current user, the Administrators group,
/// or SYSTEM. Fails closed: any lookup error yields `false`.
#[cfg(windows)]
pub fn is_trusted_owner(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{BOOL, PCWSTR};
    use windows::Win32::Security::{
        EqualSid, GetFileSecurityW, GetSecurityDescriptorOwner, IsWellKnownSid,
        WinBuiltinAdministratorsSid, WinLocalSystemSid, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, PSID, TOKEN_USER,
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let info = OWNER_SECURITY_INFORMATION.0;
    let mut needed = 0u32;

    // SAFETY: the size query passes a null descriptor with length 0. The second
    // call gets a u64-aligned buffer of at least `needed` bytes, and `owner`
    // points into that buffer, which outlives every use below.
    unsafe {
        let _ = GetFileSecurityW(
            PCWSTR(wide.as_ptr()), info, None, 0, &mut needed,
        );
        if needed == 0 { return false; }

        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let sd = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
        if !GetFileSecurityW(PCWSTR(wide.as_ptr()), info, Some(sd), needed, &mut needed).as_bool() {
            return false;
        }

        let mut owner = PSID::default();
        let mut defaulted = BOOL::default();
        if GetSecurityDescriptorOwner(sd, &mut owner, &mut defaulted).is_err() || owner.0.is_null() {
            return false;
        }
        if IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool()
            || IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
        {
            return true;
        }

        let Some(token_user) = current_token_user() else { return false };
        let me = (*token_user.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        EqualSid(owner, me).is_ok()
    }
}

#[cfg(not(windows))]
pub fn is_trusted_owner(_path: &Path) -> bool {
    false
}

/// Raw `TOKEN_USER` of this process, cached. The buffer never moves, so the SID
/// pointer inside it stays valid for the process lifetime.
#[cfg(windows)]
fn current_token_user() -> Option<&'static [u64]> {
    use std::sync::OnceLock;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    static USER: OnceLock<Option<Box<[u64]>>> = OnceLock::new();
    USER.get_or_init(|| {
        let mut token = HANDLE::default();
        // SAFETY: standard size-query-then-fill pattern on a token we own; the
        // u64 buffer satisfies TOKEN_USER's pointer alignment.
        unsafe {
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            let mut needed = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
            let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
            let filled = needed != 0
                && GetTokenInformation(
                    token, TokenUser, Some(buf.as_mut_ptr().cast()), needed, &mut needed,
                ).is_ok();
            let _ = CloseHandle(token);
            filled.then(|| buf.into_boxed_slice())
        }
    })
    .as_deref()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn own_and_system_folders_are_trusted() {
        assert!(is_trusted_owner(&std::env::temp_dir()));
        assert!(is_trusted_owner(Path::new(r"C:\Users"))); // owned by SYSTEM
    }

    #[test]
    fn missing_or_foreign_owner_is_rejected() {
        assert!(!is_trusted_owner(Path::new(r"C:\definitely-missing-12345")));
        // Owned by TrustedInstaller: a real folder whose owner is not us.
        assert!(!is_trusted_owner(Path::new(r"C:\Windows\WinSxS")));
    }
}
