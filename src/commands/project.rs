//! `IExplorerCommand` for a single project entry in the submenu.

use std::path::PathBuf;

use windows::core::{implement, InRef, Result, BOOL, PWSTR};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    ECF_DEFAULT, ECS_ENABLED,
};

use crate::dll_exports::ModuleRef;
use crate::logic::{notice, terminal};

#[derive(Clone)]
#[implement(IExplorerCommand)]
pub struct ProjectCommand {
    pub name:            String,
    pub path:            PathBuf,
    pub color:           String,
    pub icon_path:       Option<String>,
    pub command:         String,
    pub force_window_id: Option<String>,
    pub data_dir:        Option<PathBuf>,
    pub module:          ModuleRef,
}

impl IExplorerCommand_Impl for ProjectCommand_Impl {
    fn GetTitle(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_cotaskmem_wstring(&self.name))
    }

    fn GetIcon(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        match &self.icon_path {
            Some(s) if !s.is_empty() => Ok(alloc_cotaskmem_wstring(s)),
            _ => Err(E_NOTIMPL.into()),
        }
    }

    fn GetToolTip(&self, _items: InRef<IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_cotaskmem_wstring(&self.path.display().to_string()))
    }

    fn GetCanonicalName(&self) -> Result<windows_core::GUID> {
        Err(E_NOTIMPL.into())
    }

    fn GetState(&self, _items: InRef<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }

    fn Invoke(&self, _items: InRef<IShellItemArray>, _pbc: InRef<IBindCtx>) -> Result<()> {
        report(terminal::open_tab(&terminal::Tab {
            name:      &self.name,
            path:      &self.path,
            color:     &self.color,
            command:   &self.command,
            window_id: self.force_window_id.as_deref(),
            data_dir:  self.data_dir.as_deref(),
        }));
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

/// Shows a failure to the user without holding up Explorer, which waits for `Invoke`.
pub(crate) fn report(result: std::result::Result<(), String>) {
    let Err(text) = result else { return };
    let module = ModuleRef::new(); // the DLL must stay loaded while the box is open
    std::thread::spawn(move || {
        let _module = module;
        notice::show_error(&text);
    });
}

/// Allocates a null-terminated UTF-16 string via `CoTaskMemAlloc`, which the
/// Shell caller frees via `CoTaskMemFree`.
pub(crate) fn alloc_cotaskmem_wstring(s: &str) -> PWSTR {
    use windows::Win32::System::Com::CoTaskMemAlloc;
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_count = wide.len() * 2;
    unsafe {
        let ptr = CoTaskMemAlloc(byte_count) as *mut u16;
        if ptr.is_null() { return PWSTR::null(); }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        PWSTR(ptr)
    }
}
