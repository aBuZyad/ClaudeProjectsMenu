//! Safe replacement of small files.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// Writes a sibling temp file, then renames it over `path`. A crash or a power cut
/// leaves either the old file or the new one, never half of one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{}.{}.tmp", name.to_string_lossy(), std::process::id()));
    let result = File::create(&tmp)
        .and_then(|mut f| { f.write_all(bytes)?; f.sync_all() })
        .and_then(|()| fs::rename(&tmp, path));
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;

    #[test]
    fn replaces_content_and_leaves_no_temp_file() {
        let t = TestDir::new("atomic");
        let f = t.path().join("sub").join("a.json");
        write_atomic(&f, b"one, a longer text").unwrap();
        write_atomic(&f, b"two").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"two");
        assert_eq!(fs::read_dir(f.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn failed_write_keeps_the_old_file() {
        let t = TestDir::new("atomic_fail");
        // A folder in the way makes the final rename fail.
        let target = t.mkdir("busy");
        fs::write(target.join("inside"), "kept").unwrap();
        assert!(write_atomic(&target, b"x").is_err());
        assert_eq!(fs::read(target.join("inside")).unwrap(), b"kept");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1, "no temp file left");
    }
}
