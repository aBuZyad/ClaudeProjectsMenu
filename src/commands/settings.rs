//! `IExplorerCommand` that launches the Settings UI executable.

use std::path::PathBuf;

use windows::core::{implement, InRef, Result, BOOL, PWSTR};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    ECF_DEFAULT, ECS_ENABLED,
};

use super::project::{alloc_cotaskmem_wstring, report};
use crate::dll_exports::ModuleRef;
use crate::logic::terminal;

#[derive(Clone)]
#[implement(IExplorerCommand)]
pub struct SettingsCommand {
    pub label:        String,
    pub icon_path:    Option<String>,
    pub install_root: PathBuf,
    pub module:       ModuleRef,
}

impl IExplorerCommand_Impl for SettingsCommand_Impl {
    fn GetTitle(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_cotaskmem_wstring(&self.label))
    }
    fn GetIcon(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        match &self.icon_path {
            Some(s) if !s.is_empty() => Ok(alloc_cotaskmem_wstring(s)),
            _ => Err(E_NOTIMPL.into()),
        }
    }
    fn GetToolTip(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetCanonicalName(&self) -> Result<windows_core::GUID> { Err(E_NOTIMPL.into()) }
    fn GetState(&self, _items: InRef<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }
    fn Invoke(&self, _items: InRef<IShellItemArray>, _pbc: InRef<IBindCtx>) -> Result<()> {
        report(terminal::launch_settings_ui(&self.install_root));
        Ok(())
    }
    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> { Err(E_NOTIMPL.into()) }
}
