//! The top-level "Claude Projects" cascade entry.
//!
//! Windows Shell instantiates this via the CLSID advertised in `AppxManifest.xml`.
//! Reports `ECF_HASSUBCOMMANDS`; when the user hovers, Shell calls
//! `EnumSubCommands()` and we build a fresh submenu from current config + filesystem.

use std::sync::Mutex;

use windows::core::{implement, InRef, Result, BOOL, PWSTR};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    ECS_ENABLED,
};

use super::enumerator::SubmenuEnumerator;
use super::project::alloc_cotaskmem_wstring;
use crate::dll_exports::ModuleRef;
use crate::logic::config::{self, Config};
use crate::logic::dll_path::dll_folder;

#[implement(IExplorerCommand)]
pub struct RootCommand {
    cached_config: Mutex<Option<Config>>,
    _module:       ModuleRef,
}

impl RootCommand {
    pub fn new() -> Self {
        Self { cached_config: Mutex::new(None), _module: ModuleRef::new() }
    }

    fn config(&self) -> Config {
        let mut guard = self.cached_config.lock().unwrap();
        if let Some(c) = guard.as_ref() {
            return c.clone();
        }
        let start = dll_folder().unwrap_or_else(|| std::path::PathBuf::from("."));
        // install_root = the folder containing our DLL (for icons). config.json may live
        // either there (package default) or in LOCALAPPDATA (user overrides) — logic::load
        // handles the precedence.
        let root = config::find_install_root(&start).unwrap_or(start);
        let cfg = config::load(Some(&root)).unwrap_or_else(|_| {
            // Damaged settings: the menu still works, and Settings explains it.
            Config { install_root: root.clone(), data_dir: config::user_data_dir(), ..Config::default() }
        });
        *guard = Some(cfg.clone());
        cfg
    }
}

impl Default for RootCommand {
    fn default() -> Self { Self::new() }
}

impl IExplorerCommand_Impl for RootCommand_Impl {
    fn GetTitle(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        let cfg = self.config();
        Ok(alloc_cotaskmem_wstring(&cfg.menu_labels.projects_submenu))
    }

    fn GetIcon(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        let cfg = self.config();
        let icon_path = cfg.install_root.join("icons").join("claude-main.ico");
        if icon_path.is_file() {
            Ok(alloc_cotaskmem_wstring(&icon_path.display().to_string()))
        } else {
            Err(E_NOTIMPL.into())
        }
    }

    fn GetToolTip(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<windows_core::GUID> {
        Err(E_NOTIMPL.into())
    }

    fn GetState(&self, _items: InRef<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }

    fn Invoke(&self, _items: InRef<IShellItemArray>, _pbc: InRef<IBindCtx>) -> Result<()> {
        // The cascade header itself does nothing; Shell expands the submenu instead.
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        // ECF_HASSUBCOMMANDS = 0x01
        Ok(0x0000_0001)
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        let cfg = self.config();
        Ok(IEnumExplorerCommand::from(SubmenuEnumerator::new(&cfg)))
    }
}

