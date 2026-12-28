//! Puts the signed package and its certificate inside the installer. make-bundle.ps1
//! names them in CPM_MSIX and CPM_CER; any other build gets an installer without a
//! package, which says so when started.

include!("../build-support/resource.rs");

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
  </windowsSettings></application>
</assembly>
"#;

fn main() {
    embed("ClaudeProjectsMenu-Setup.exe", "Claude Projects Menu Setup", Some(MANIFEST));
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    // Setup is opened from Downloads and starts itself as administrator, so it must never
    // load a DLL lying next to it: imported DLLs come from System32 only.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    for (variable, name) in [("CPM_MSIX", "package.msix"), ("CPM_CER", "package.cer")] {
        println!("cargo:rerun-if-env-changed={variable}");
        let bytes = match env::var(variable) {
            Ok(file) => {
                println!("cargo:rerun-if-changed={file}");
                fs::read(&file).unwrap_or_else(|e| panic!("{variable}={file}: {e}"))
            }
            Err(_) => Vec::new(),
        };
        fs::write(out.join(name), bytes).unwrap();
    }
}
