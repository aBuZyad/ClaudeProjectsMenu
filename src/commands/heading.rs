//! The gray title above a group of projects. It cannot be clicked.
//!
//! Not a separator line, because Windows 11 draws none inside a submenu. Tried on
//! build 26300 (2026-12-28): `ECF_SEPARATORBEFORE` and `ECF_SEPARATORAFTER` are ignored,
//! and an `ECF_ISSEPARATOR` entry shows as ordinary text, or not at all without a title.

use windows::core::{implement, InRef, Result, BOOL, PWSTR};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    ECF_DEFAULT, ECS_DISABLED,
};

use super::project::alloc_cotaskmem_wstring;
use crate::dll_exports::ModuleRef;

#[implement(IExplorerCommand)]
pub struct HeadingCommand {
    pub title:  &'static str,
    pub module: ModuleRef,
}

impl IExplorerCommand_Impl for HeadingCommand_Impl {
    fn GetTitle(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_cotaskmem_wstring(self.title))
    }
    fn GetIcon(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> { Err(E_NOTIMPL.into()) }
    fn GetToolTip(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> { Err(E_NOTIMPL.into()) }
    fn GetCanonicalName(&self) -> Result<windows_core::GUID> { Err(E_NOTIMPL.into()) }
    fn GetState(&self, _items: InRef<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_DISABLED.0 as u32)
    }
    fn Invoke(&self, _items: InRef<IShellItemArray>, _pbc: InRef<IBindCtx>) -> Result<()> { Ok(()) }
    fn GetFlags(&self) -> Result<u32> { Ok(ECF_DEFAULT.0 as u32) }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> { Err(E_NOTIMPL.into()) }
}
