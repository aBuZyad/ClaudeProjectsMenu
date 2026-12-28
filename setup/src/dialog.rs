//! The installer's windows: standard Windows task dialogs.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{w, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, IDCANCEL};

const TITLE: PCWSTR = w!("Claude Projects Menu Setup");
const WAIT: i32 = 100;

#[derive(Clone, Copy, PartialEq)]
pub enum Icon { App, Error }

/// Shows a question or a message. `buttons` are (id, label); the first is the default.
/// Returns the id of the pressed button, or 0 if the window was closed.
pub fn ask(icon: Icon, heading: &str, text: &str, buttons: &[(i32, &str)]) -> i32 {
    let labels: Vec<HSTRING> = buttons.iter().map(|b| HSTRING::from(b.1)).collect();
    let items: Vec<TASKDIALOG_BUTTON> = buttons.iter().zip(&labels)
        .map(|(b, l)| TASKDIALOG_BUTTON { nButtonID: b.0, pszButtonText: PCWSTR(l.as_ptr()) })
        .collect();
    let pressed = show(icon, heading, text, &items, TDF_ALLOW_DIALOG_CANCELLATION, None, 0);
    if pressed == IDCANCEL.0 { 0 } else { pressed }
}

/// Runs `work` on another thread behind a "please wait" window that cannot be closed.
pub fn wait<T: Send>(heading: &str, text: &str, work: impl FnOnce() -> T + Send) -> T {
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        let worker = s.spawn(|| {
            // Set even if `work` panics, or the window would stay open for ever.
            struct Done<'a>(&'a AtomicBool);
            impl Drop for Done<'_> { fn drop(&mut self) { self.0.store(true, Ordering::Release); } }
            let _done = Done(&done);
            work()
        });
        let button = [TASKDIALOG_BUTTON { nButtonID: WAIT, pszButtonText: w!("Please wait") }];
        show(Icon::App, heading, text, &button, TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER,
            Some(on_wait), (&raw const done) as isize);
        worker.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
    })
}

unsafe extern "system" fn on_wait(hwnd: HWND, message: u32, _: WPARAM, _: LPARAM, data: isize) -> HRESULT {
    // SAFETY: `data` is the `done` flag of `wait`, which outlives the window.
    let done = unsafe { &*(data as *const AtomicBool) }.load(Ordering::Acquire);
    let send = |m: TASKDIALOG_MESSAGES, w: usize, l: isize| unsafe {
        SendMessageW(hwnd, m.0 as u32, Some(WPARAM(w)), Some(LPARAM(l)));
    };
    match TASKDIALOG_NOTIFICATIONS(message as i32) {
        TDN_CREATED => {
            send(TDM_SET_PROGRESS_BAR_MARQUEE, 1, 0);
            send(TDM_ENABLE_BUTTON, WAIT as usize, 0);
        }
        TDN_TIMER if done => {
            send(TDM_ENABLE_BUTTON, WAIT as usize, 1);
            send(TDM_CLICK_BUTTON, WAIT as usize, 0);
        }
        TDN_BUTTON_CLICKED if !done => return S_FALSE,
        _ => {}
    }
    S_OK
}

fn show(
    icon: Icon, heading: &str, text: &str, buttons: &[TASKDIALOG_BUTTON],
    flags: TASKDIALOG_FLAGS, callback: PFTASKDIALOGCALLBACK, data: isize,
) -> i32 {
    let (heading, text) = (HSTRING::from(heading), HSTRING::from(text));
    // SAFETY: every pointer in `config` outlives the call. Resource 1 is our icon.
    unsafe {
        let config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            hInstance: GetModuleHandleW(None).map(Into::into).unwrap_or_default(),
            dwFlags: flags | TDF_SIZE_TO_CONTENT,
            pszWindowTitle: TITLE,
            Anonymous1: TASKDIALOGCONFIG_0 {
                pszMainIcon: if icon == Icon::Error { TD_ERROR_ICON } else { PCWSTR(1 as _) },
            },
            pszMainInstruction: PCWSTR(heading.as_ptr()),
            pszContent: PCWSTR(text.as_ptr()),
            cButtons: buttons.len() as u32,
            pButtons: buttons.as_ptr(),
            pfCallback: callback,
            lpCallbackData: data,
            ..Default::default()
        };
        let mut pressed = 0;
        let _ = TaskDialogIndirect(&config, Some(&mut pressed), None, None);
        pressed
    }
}
