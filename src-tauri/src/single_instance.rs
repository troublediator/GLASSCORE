use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE, WaitForSingleObject, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, FindWindowW, ASFW_ANY};

const ACTIVATE_EVENT: PCWSTR = w!("Local\\GLASSCORE.Activate");

pub fn claim() -> bool {
    unsafe {
        match CreateMutexW(None, false, w!("Local\\GLASSCORE.SingleInstance")) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(handle);
                    focus_existing();
                    false
                } else {
                    // HANDLE is Copy and does not close itself. Leak one copy so the
                    // named mutex stays owned for the life of the process.
                    let _owned = Box::leak(Box::new(handle));
                    true
                }
            }
            Err(_) => true,
        }
    }
}

fn activate_event(name: PCWSTR) -> Option<HANDLE> {
    unsafe { CreateEventW(None, false, false, name) }.ok()
}

fn signal(name: PCWSTR) -> bool {
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, name) else {
            return false;
        };
        let sent = SetEvent(event).is_ok();
        let _ = CloseHandle(event);
        sent
    }
}

/// Reveal the control center through Tauri when another launch asks for it.
/// Showing the HWND from outside leaves Tauri believing the window is hidden,
/// and the close button then cannot hide it.
pub fn listen(app: AppHandle) {
    let Some(event) = activate_event(ACTIVATE_EVENT) else {
        return;
    };
    let raw = event.0 as usize;
    let _ = thread::Builder::new()
        .name("glasscore-activate".into())
        .spawn(move || {
            let event = HANDLE(raw as *mut std::ffi::c_void);
            while unsafe { WaitForSingleObject(event, INFINITE) } == WAIT_OBJECT_0 {
                if let Some(window) = app.get_webview_window("main") {
                    crate::focus::reveal(&window);
                }
            }
        });
}

fn focus_existing() {
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    if signal(ACTIVATE_EVENT) {
        return;
    }
    for _ in 0..20 {
        let found = unsafe { FindWindowW(None, w!("GLASSCORE")) };
        if let Ok(hwnd) = found {
            crate::focus::force_foreground(hwnd);
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_signal_reaches_the_listener() {
        let name = w!("Local\\GLASSCORE.Activate.Test");
        let listener = activate_event(name).expect("event");
        assert_ne!(unsafe { WaitForSingleObject(listener, 0) }, WAIT_OBJECT_0);
        assert!(signal(name));
        assert_eq!(unsafe { WaitForSingleObject(listener, 0) }, WAIT_OBJECT_0);
        let _ = unsafe { CloseHandle(listener) };
    }
}
