//! `IClassFactory` that creates the command for one place of the menu when the Shell
//! requests its CLSID, advertised in `AppxManifest.xml`.

use windows::core::{implement, IUnknown, InRef, Interface, Result, BOOL, GUID};
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_NOINTERFACE};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};

use crate::commands::layout;
use crate::dll_exports::ModuleRef;

#[implement(IClassFactory)]
pub struct PlaceFactory {
    place: usize,
    _module: ModuleRef,
}

impl PlaceFactory {
    pub fn new(place: usize) -> Self { Self { place, _module: ModuleRef::new() } }
}

impl IClassFactory_Impl for PlaceFactory_Impl {
    fn CreateInstance(
        &self,
        outer: InRef<IUnknown>,
        iid: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }

        let inst = layout::command_at(self.place);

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
