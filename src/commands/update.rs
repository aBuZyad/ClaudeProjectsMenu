//! The menu entry shown while a newer version is available. Opens the download page.

use windows::core::{implement, InRef, Result, BOOL, PWSTR};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    ECF_DEFAULT, ECS_ENABLED,
};

use super::project::alloc_cotaskmem_wstring;
use crate::dll_exports::ModuleRef;
use crate::logic::{notice, update};

#[derive(Clone)]
#[implement(IExplorerCommand)]
pub struct UpdateCommand {
    pub version:   update::Version,
    pub icon_path: Option<String>,
    pub module:    ModuleRef,
}

impl IExplorerCommand_Impl for UpdateCommand_Impl {
    fn GetTitle(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_cotaskmem_wstring(&format!("Update available: {}", self.version)))
    }
    fn GetIcon(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        self.icon_path.as_deref().map(alloc_cotaskmem_wstring).ok_or_else(|| E_NOTIMPL.into())
    }
    fn GetToolTip(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> { Err(E_NOTIMPL.into()) }
    fn GetCanonicalName(&self) -> Result<windows_core::GUID> { Err(E_NOTIMPL.into()) }
    fn GetState(&self, _items: InRef<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }
    fn Invoke(&self, _items: InRef<IShellItemArray>, _pbc: InRef<IBindCtx>) -> Result<()> {
        // Starting a browser can take a moment, and Explorer waits for `Invoke`.
        let module = ModuleRef::new(); // the DLL must stay loaded until the thread ends
        std::thread::spawn(move || {
            let _module = module;
            if let Err(text) = update::open_download_page() { notice::show_error(&text); }
        });
        Ok(())
    }
    fn GetFlags(&self) -> Result<u32> { Ok(ECF_DEFAULT.0 as u32) }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> { Err(E_NOTIMPL.into()) }
}
