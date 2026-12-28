//! A line of the first level that opens a menu, and a line that is not in use.

use windows::core::{implement, InRef, Result, BOOL, PWSTR};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    ECF_DEFAULT, ECF_HASSUBCOMMANDS, ECS_ENABLED, ECS_HIDDEN,
};

use super::enumerator::EntryEnumerator;
use super::layout::{self, Entries};
use super::tab::alloc_cotaskmem_wstring;
use crate::dll_exports::ModuleRef;

/// Its entries must not be menus themselves: Windows opens those empty.
#[implement(IExplorerCommand)]
pub struct MenuCommand {
    pub title:     &'static str,
    pub icon_path: Option<String>,
    pub entries:   Entries,
    pub module:    ModuleRef,
}

impl IExplorerCommand_Impl for MenuCommand_Impl {
    fn GetTitle(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_cotaskmem_wstring(self.title))
    }
    fn GetIcon(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        self.icon_path.as_deref().map(alloc_cotaskmem_wstring).ok_or_else(|| E_NOTIMPL.into())
    }
    fn GetToolTip(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> { Err(E_NOTIMPL.into()) }
    fn GetCanonicalName(&self) -> Result<windows_core::GUID> { Err(E_NOTIMPL.into()) }
    fn GetState(&self, _items: InRef<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }
    fn Invoke(&self, _items: InRef<IShellItemArray>, _pbc: InRef<IBindCtx>) -> Result<()> { Ok(()) }
    fn GetFlags(&self) -> Result<u32> { Ok(ECF_HASSUBCOMMANDS.0 as u32) }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        let items = match &self.entries {
            Entries::Ready(items) => items.clone(),
            Entries::AllProjects => layout::all_projects(),
        };
        Ok(EntryEnumerator::new(items).into())
    }
}

#[implement(IExplorerCommand)]
pub struct UnusedPlace {
    pub module: ModuleRef,
}

impl IExplorerCommand_Impl for UnusedPlace_Impl {
    fn GetTitle(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> { Ok(alloc_cotaskmem_wstring("")) }
    fn GetIcon(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> { Err(E_NOTIMPL.into()) }
    fn GetToolTip(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> { Err(E_NOTIMPL.into()) }
    fn GetCanonicalName(&self) -> Result<windows_core::GUID> { Err(E_NOTIMPL.into()) }
    fn GetState(&self, _items: InRef<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_HIDDEN.0 as u32)
    }
    fn Invoke(&self, _items: InRef<IShellItemArray>, _pbc: InRef<IBindCtx>) -> Result<()> { Ok(()) }
    fn GetFlags(&self) -> Result<u32> { Ok(ECF_DEFAULT.0 as u32) }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> { Err(E_NOTIMPL.into()) }
}
