use std::thread;
use std::time::Duration;

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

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

fn focus_existing() {
    for _ in 0..20 {
        let found = unsafe { FindWindowW(None, w!("GLASSCORE")) };
        if let Ok(hwnd) = found {
            crate::focus::force_foreground(hwnd);
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}
