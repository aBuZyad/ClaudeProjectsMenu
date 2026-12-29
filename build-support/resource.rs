// Included by the build scripts of `launcher` and `setup`. Embeds the icon and version
// shown by Task Manager and file properties, using the Windows SDK's `rc.exe` (the SDK
// is already needed to pack the MSIX).

use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

/// Embeds the icon, the version info and, if given, an application manifest.
fn embed(file_name: &str, description: &str, manifest: Option<&str>) {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../build-support/resource.rs");
    println!("cargo:rerun-if-changed=../icons/claude-main.ico");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") { return; }

    let icon = fs::canonicalize("../icons/claude-main.ico")
        .expect("icons/claude-main.ico is missing; run scripts/gen-icons.ps1");
    // canonicalize adds a \\?\ prefix that rc.exe rejects.
    let icon = icon.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "\\\\");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let commas = version.replace('.', ",");

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let (rc, res) = (out.join("app.rc"), out.join("app.res"));
    let manifest = manifest.map(|text| {
        let file = out.join("app.manifest");
        fs::write(&file, text).unwrap();
        format!("1 24 \"{}\"\n", file.to_string_lossy().replace('\\', "\\\\"))
    }).unwrap_or_default();
    fs::write(&rc, format!(r#"{manifest}1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {commas},0
PRODUCTVERSION {commas},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "BuZyad Labs"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "OriginalFilename", "{file_name}"
      VALUE "ProductName", "Claude Projects Menu"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#)).unwrap();

    let status = Command::new(find_rc())
        .arg("/nologo").arg("/fo").arg(&res).arg(&rc)
        .status().expect("could not run rc.exe");
    assert!(status.success(), "rc.exe failed");
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

/// Newest `rc.exe` in the Windows SDK.
fn find_rc() -> PathBuf {
    let base = PathBuf::from(env::var_os("ProgramFiles(x86)").expect("ProgramFiles(x86) not set"))
        .join(r"Windows Kits\10\bin");
    let mut found: Vec<PathBuf> = fs::read_dir(&base).into_iter().flatten().flatten()
        .map(|e| e.path().join(r"x64\rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found.pop().unwrap_or_else(|| panic!("rc.exe not found under {}; install the Windows SDK", base.display()))
}
