//! `IClassFactory` that creates instances of `RootCommand` when the Shell
//! requests the CLSID advertised in `AppxManifest.xml`.

use windows::core::{implement, IUnknown, InRef, Interface, Result, BOOL, GUID};
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_NOINTERFACE};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};

use crate::commands::root::RootCommand;
use crate::dll_exports::ModuleRef;

#[implement(IClassFactory)]
pub struct RootCommandFactory {
    _module: ModuleRef,
}

impl RootCommandFactory {
    pub fn new() -> Self { Self { _module: ModuleRef::new() } }
}

impl Default for RootCommandFactory {
    fn default() -> Self { Self::new() }
}

impl IClassFactory_Impl for RootCommandFactory_Impl {
    fn CreateInstance(
        &self,
        outer: InRef<IUnknown>,
        iid: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }

        let inst: windows::Win32::UI::Shell::IExplorerCommand =
            RootCommand::new().into();

        unsafe {
            if iid.is_null() || object.is_null() {
                return Err(E_NOINTERFACE.into());
            }
            inst.query(&*iid, object).ok()
        }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            crate::dll_exports::inc_lock();
        } else {
            crate::dll_exports::dec_lock();
        }
        Ok(())
    }
}
