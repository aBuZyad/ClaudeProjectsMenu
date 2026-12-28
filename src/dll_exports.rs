//! C ABI entry points exported from the DLL.
//!
//! Windows calls these directly (via `LoadLibrary` + `GetProcAddress`) when:
//!   - `DllGetClassObject` — the Shell wants our class factory for a CLSID
//!   - `DllCanUnloadNow`   — the Shell checks whether it can unload the DLL
//!
//! Both are declared `extern "system"` (stdcall-adjacent on x64) and `#[no_mangle]`
//! so they appear in the DLL's export table with the standard names.

use std::sync::atomic::{AtomicI32, Ordering};

use windows::core::{Interface, GUID, HRESULT};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, E_INVALIDARG, S_FALSE, S_OK};
use windows::Win32::System::Com::IClassFactory;

use crate::class_factory::RootCommandFactory;
use crate::interop::CLSID_ROOT_COMMAND;

/// Live COM objects plus `LockServer` locks. The DLL may be unloaded only at zero.
static MODULE_REFS: AtomicI32 = AtomicI32::new(0);

pub fn inc_lock() { MODULE_REFS.fetch_add(1, Ordering::AcqRel); }
pub fn dec_lock() { MODULE_REFS.fetch_sub(1, Ordering::AcqRel); }

/// Keeps the DLL loaded while it exists. Every `#[implement]` struct must hold one,
/// as its last field, so it is released after the object's other fields.
pub struct ModuleRef(());

impl ModuleRef {
    pub fn new() -> Self { inc_lock(); Self(()) }
}

impl Default for ModuleRef {
    fn default() -> Self { Self::new() }
}

impl Clone for ModuleRef {
    fn clone(&self) -> Self { Self::new() }
}

impl Drop for ModuleRef {
    fn drop(&mut self) { dec_lock(); }
}

/// Returns `S_OK` when no COM object of ours is alive and no server lock is held,
/// meaning COM may unload the DLL safely. Otherwise `S_FALSE`.
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if MODULE_REFS.load(Ordering::Acquire) == 0 { S_OK } else { S_FALSE }
}

/// Returns a class factory for the requested CLSID.
///
/// # Safety
/// Called by Windows COM infrastructure. `rclsid`, `riid`, and `ppv` are valid pointers.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_INVALIDARG;
    }
    unsafe { *ppv = std::ptr::null_mut(); }

    let clsid = unsafe { *rclsid };
    if clsid != CLSID_ROOT_COMMAND {
        return CLASS_E_CLASSNOTAVAILABLE;
    }

    // Build the factory and query for the requested interface.
    let factory: IClassFactory = RootCommandFactory::new().into();
    match unsafe { factory.query(&*riid, ppv) } {
        S_OK => S_OK,
        hr => hr,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};
    use windows::core::PWSTR;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{IEnumExplorerCommand, IExplorerCommand, ECS_DISABLED};

    fn title(cmd: &IExplorerCommand) -> String {
        unsafe {
            let p: PWSTR = cmd.GetTitle(None).unwrap();
            let s = p.to_string().unwrap();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }
    }

    fn drain(e: &IEnumExplorerCommand, batch: usize) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let mut got: Vec<Option<IExplorerCommand>> = vec![None; batch];
            let mut n = 0u32;
            let hr = unsafe { e.Next(&mut got, Some(&mut n)) };
            assert_eq!(got.iter().flatten().count(), n as usize);
            out.extend(got.iter().flatten().map(title));
            if hr != S_OK { return out; }
        }
    }

    /// The live-object count is process-wide, so tests that create COM objects take turns.
    static COM_TESTS: Mutex<()> = Mutex::new(());

    fn com_test() -> MutexGuard<'static, ()> {
        COM_TESTS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Every kind of object we hand out must block unloading until its last release.
    #[test]
    fn dll_stays_loaded_while_any_object_is_alive() {
        let _turn = com_test();
        assert_eq!(DllCanUnloadNow(), S_OK, "nothing is alive yet");
        unsafe {
            let mut raw = std::ptr::null_mut();
            DllGetClassObject(&CLSID_ROOT_COMMAND, &IClassFactory::IID, &mut raw).unwrap();
            let factory = IClassFactory::from_raw(raw);
            assert_eq!(DllCanUnloadNow(), S_FALSE, "factory");

            let root: IExplorerCommand = factory.CreateInstance(None).unwrap();
            drop(factory);
            assert_eq!(DllCanUnloadNow(), S_FALSE, "root command");

            let menu = root.EnumSubCommands().unwrap();
            drop(root);
            assert_eq!(DllCanUnloadNow(), S_FALSE, "enumerator");

            let copy = menu.Clone().unwrap();
            drop(menu);
            assert_eq!(DllCanUnloadNow(), S_FALSE, "cloned enumerator");

            let mut got = [None];
            assert_eq!(copy.Next(&mut got, None), S_OK);
            drop(copy);
            assert_eq!(DllCanUnloadNow(), S_FALSE, "menu entry");

            let second_ref = got[0].clone();
            drop(got);
            assert_eq!(DllCanUnloadNow(), S_FALSE, "second reference to the entry");
            drop(second_ref);
        }
        assert_eq!(DllCanUnloadNow(), S_OK, "everything was released");
    }

    #[test]
    fn failed_requests_do_not_keep_the_dll_loaded() {
        let _turn = com_test();
        let mut raw = std::ptr::null_mut();
        let hr = unsafe { DllGetClassObject(&CLSID_ROOT_COMMAND, &IExplorerCommand::IID, &mut raw) };
        assert!(hr.is_err());
        assert_eq!(DllCanUnloadNow(), S_OK);
    }

    #[test]
    fn lock_server_keeps_the_dll_loaded() {
        let _turn = com_test();
        unsafe {
            let mut raw = std::ptr::null_mut();
            DllGetClassObject(&CLSID_ROOT_COMMAND, &IClassFactory::IID, &mut raw).unwrap();
            let factory = IClassFactory::from_raw(raw);
            factory.LockServer(true).unwrap();
            drop(factory);
            assert_eq!(DllCanUnloadNow(), S_FALSE);

            DllGetClassObject(&CLSID_ROOT_COMMAND, &IClassFactory::IID, &mut raw).unwrap();
            IClassFactory::from_raw(raw).LockServer(false).unwrap();
        }
        assert_eq!(DllCanUnloadNow(), S_OK);
    }

    /// Walks the whole menu through COM, the way Explorer does.
    #[test]
    fn menu_can_be_enumerated_through_com() {
        let _turn = com_test();
        unsafe {
            let mut raw = std::ptr::null_mut();
            DllGetClassObject(&CLSID_ROOT_COMMAND, &IClassFactory::IID, &mut raw).unwrap();
            let factory = IClassFactory::from_raw(raw);
            let root: IExplorerCommand = factory.CreateInstance(None).unwrap();
            assert!(!title(&root).is_empty());

            let menu = root.EnumSubCommands().unwrap();
            let titles = drain(&menu, 1);
            assert!(!titles.is_empty(), "Settings is always present");
            assert!(titles.iter().all(|t| !t.is_empty()));

            // Group titles cannot be clicked, and each has a project below it.
            menu.Reset().unwrap();
            let mut entry = [None];
            let mut after_heading = false;
            while menu.Next(&mut entry, None).is_ok() {
                let Some(e) = entry[0].take() else { break };
                let heading = e.GetState(None, false).unwrap() == ECS_DISABLED.0 as u32;
                assert!(!(heading && after_heading), "two titles in a row");
                after_heading = heading;
            }
            assert!(!after_heading, "a title with nothing below it");

            menu.Reset().unwrap();
            assert_eq!(drain(&menu, 7), titles, "batch size must not matter");

            menu.Reset().unwrap();
            menu.Skip(1).unwrap();
            let copy = menu.Clone().unwrap();
            assert_eq!(drain(&menu, 3), titles[1..]);
            assert_eq!(drain(&copy, 3), titles[1..], "a clone keeps its own position");
        }
    }

    #[test]
    fn a_newer_version_is_in_the_menu_unless_turned_off() {
        use crate::commands::enumerator::SubmenuEnumerator;
        use crate::logic::{config::Config, test_dir::TestDir, update};
        let _turn = com_test();
        let t = TestDir::new("menu_update");
        update::record(t.path(), update::Version::parse("9999.0.0")).unwrap();
        let mut cfg = Config {
            data_dir: Some(t.path().into()), claude_home: Some(r"Z:\none".into()), ..Config::default()
        };
        let titles = |cfg: &Config| drain(&SubmenuEnumerator::new(cfg).into(), 4);
        assert_eq!(titles(&cfg)[1], "Update available: 9999.0.0");
        cfg.check_for_updates = false;
        assert!(!titles(&cfg).iter().any(|t| t.starts_with("Update")));
    }

    #[test]
    fn unknown_class_is_refused() {
        let mut raw = std::ptr::null_mut();
        let hr = unsafe { DllGetClassObject(&GUID::zeroed(), &IClassFactory::IID, &mut raw) };
        assert_eq!(hr, CLASS_E_CLASSNOTAVAILABLE);
        assert!(raw.is_null());
    }
}
