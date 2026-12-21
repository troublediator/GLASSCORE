use std::thread;
use std::time::Duration;

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
};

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
            unsafe {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
                let _ = SetForegroundWindow(hwnd);
            }
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}
