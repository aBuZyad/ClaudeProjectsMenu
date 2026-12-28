//! Trust in the package's certificate: `LocalMachine\TrustedPeople` only, never `Root`.
//! Reading needs no special rights; changing it needs administrator rights.

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Security::Cryptography::*;

/// Keys replaced by a newer one. Trust in them is withdrawn on install.
/// Same list as `$RetiredThumbprints` in scripts/signing.ps1.
const RETIRED: [[u8; 20]; 2] = [[
    0x65, 0x84, 0x5F, 0x8E, 0xC3, 0x55, 0x93, 0x9B, 0xD8, 0xF8,
    0x9F, 0xFC, 0x58, 0xBF, 0x45, 0x96, 0xC1, 0x24, 0x6E, 0x70,
], [
    0x36, 0x6C, 0x25, 0x56, 0xA5, 0xA2, 0x13, 0x70, 0x4E, 0x61,
    0xBA, 0x71, 0xCE, 0xEE, 0x8E, 0xAD, 0x4D, 0x11, 0x39, 0x03,
]];

struct Store(HCERTSTORE);

impl Store {
    fn open(name: PCWSTR, write: bool) -> Result<Self> {
        let access = if write { CERT_OPEN_STORE_FLAGS(0) } else { CERT_STORE_READONLY_FLAG };
        let flags = CERT_OPEN_STORE_FLAGS(CERT_SYSTEM_STORE_LOCAL_MACHINE_ID << CERT_SYSTEM_STORE_LOCATION_SHIFT)
            | CERT_STORE_OPEN_EXISTING_FLAG | access;
        // SAFETY: `name` is a static wide string, which this provider expects.
        unsafe {
            CertOpenStore(CERT_STORE_PROV_SYSTEM_W, CERT_QUERY_ENCODING_TYPE(0), None, flags, Some(name.as_ptr().cast()))
        }.map(Store)
    }

    /// The certificate with this SHA-1 thumbprint. The caller must free or delete it.
    fn find(&self, thumbprint: &[u8; 20]) -> Option<*mut CERT_CONTEXT> {
        let blob = CRYPT_INTEGER_BLOB { cbData: 20, pbData: thumbprint.as_ptr().cast_mut() };
        // SAFETY: `blob` and the bytes it points to outlive the call.
        let found = unsafe {
            CertFindCertificateInStore(self.0, X509_ASN_ENCODING, 0, CERT_FIND_SHA1_HASH, Some((&raw const blob).cast()), None)
        };
        (!found.is_null()).then_some(found)
    }

    fn contains(&self, thumbprint: &[u8; 20]) -> bool {
        // SAFETY: `find` returned a context that nothing else frees.
        self.find(thumbprint).map(|c| unsafe { CertFreeCertificateContext(Some(c)) }).is_some()
    }

    fn delete(&self, thumbprint: &[u8; 20]) -> Result<()> {
        while let Some(c) = self.find(thumbprint) {
            // SAFETY: CertDeleteCertificateFromStore always frees `c`.
            unsafe { CertDeleteCertificateFromStore(c) }?;
        }
        Ok(())
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, closed once.
        let _ = unsafe { CertCloseStore(Some(self.0), 0) };
    }
}

fn thumbprint(certificate: &[u8]) -> Result<[u8; 20]> {
    let mut hash = [0u8; 20];
    let mut size = 20;
    // SAFETY: `hash` has room for the 20 bytes announced in `size`.
    unsafe {
        CryptHashCertificate(None, CALG_SHA1, 0, certificate, Some(hash.as_mut_ptr()), &mut size)?;
    }
    Ok(hash)
}

/// True if installing needs no change to the certificate stores.
pub fn is_ready(certificate: &[u8]) -> bool {
    let ours = thumbprint(certificate).ok()
        .zip(Store::open(w!("TrustedPeople"), false).ok())
        .is_some_and(|(t, s)| s.contains(&t));
    ours && !any_retired()
}

fn any_retired() -> bool {
    [w!("TrustedPeople"), w!("Root")].into_iter()
        .filter_map(|n| Store::open(n, false).ok())
        .any(|s| RETIRED.iter().any(|t| s.contains(t)))
}

/// Trusts `certificate` and stops trusting the retired ones. Needs administrator rights.
pub fn add(certificate: &[u8]) -> Result<()> {
    // SAFETY: the store is open and the slice is valid for the call.
    unsafe {
        CertAddEncodedCertificateToStore(
            Some(Store::open(w!("TrustedPeople"), true)?.0), X509_ASN_ENCODING, certificate,
            CERT_STORE_ADD_REPLACE_EXISTING, None)?;
    }
    withdraw(&RETIRED)
}

/// Stops trusting `certificate` and the retired ones. Needs administrator rights.
pub fn remove(certificate: &[u8]) -> Result<()> {
    withdraw(&[thumbprint(certificate)?])?;
    withdraw(&RETIRED)
}

fn withdraw(thumbprints: &[[u8; 20]]) -> Result<()> {
    for name in [w!("TrustedPeople"), w!("Root")] {
        let store = Store::open(name, true)?;
        for t in thumbprints { store.delete(t)?; }
    }
    Ok(())
}

/// Whether anything of ours is still trusted.
pub fn any_left(certificate: &[u8]) -> bool {
    any_retired() || thumbprint(certificate).ok()
        .zip(Store::open(w!("TrustedPeople"), false).ok())
        .is_some_and(|(t, s)| s.contains(&t))
}
