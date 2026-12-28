//! Self-cleaning temporary folder for unit tests.

use std::fs;
use std::path::{Path, PathBuf};

pub struct TestDir(PathBuf);

impl TestDir {
    /// `name` must be unique per test: tests run in parallel.
    pub fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("cpm_{}_{name}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    pub fn path(&self) -> &Path { &self.0 }
    pub fn mkdir(&self, rel: &str) -> PathBuf {
        let p = self.0.join(rel);
        fs::create_dir_all(&p).unwrap();
        p
    }
}

impl Drop for TestDir {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
