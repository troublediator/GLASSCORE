use std::ffi::c_void;

use tauri::WebviewWindow;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SetForegroundWindow,
    ShowWindow, SW_RESTORE, SW_SHOW,
};

pub fn force_foreground(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if GetForegroundWindow() == hwnd {
            return;
        }
        let current = GetCurrentThreadId();
        let foreground = GetForegroundWindow();
        let foreground_thread = GetWindowThreadProcessId(foreground, None);
        let target_thread = GetWindowThreadProcessId(hwnd, None);
        let attached_foreground = foreground_thread != 0
            && foreground_thread != current
            && AttachThreadInput(current, foreground_thread, true).as_bool();
        let attached_target = target_thread != 0
            && target_thread != current
            && target_thread != foreground_thread
            && AttachThreadInput(current, target_thread, true).as_bool();
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        let _ = SetForegroundWindow(hwnd);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        if attached_target {
            let _ = AttachThreadInput(current, target_thread, false);
        }
        if attached_foreground {
            let _ = AttachThreadInput(current, foreground_thread, false);
        }
    }
}

pub fn reveal(window: &WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    if let Ok(foreign) = window.hwnd() {
        force_foreground(HWND(foreign.0 as *mut c_void));
    }
    let _ = window.set_focus();
}

/// Keep the control center inside the work area on small or scaled screens.
pub fn fit_to_screen(app: &tauri::AppHandle) {
    use crate::pure::{fit_in_work_area, ScreenRect};
    use tauri::{Manager, PhysicalPosition, PhysicalSize};

    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let (Ok(position), Ok(outer), Ok(inner)) = (window.outer_position(), window.outer_size(), window.inner_size()) else {
        return;
    };
    let monitor = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let area = monitor.work_area();
    let Some(next) = fit_in_work_area(
        ScreenRect { x: position.x, y: position.y, w: outer.width as i32, h: outer.height as i32 },
        ScreenRect { x: area.position.x, y: area.position.y, w: area.size.width as i32, h: area.size.height as i32 },
    ) else {
        return;
    };
    let width = (next.w as u32).saturating_sub(outer.width.saturating_sub(inner.width)).max(1);
    let height = (next.h as u32).saturating_sub(outer.height.saturating_sub(inner.height)).max(1);
    let scale = monitor.scale_factor();
    let min_width = ((920.0 * scale) as u32).min(width);
    let min_height = ((640.0 * scale) as u32).min(height);
    let _ = window.set_min_size(Some(PhysicalSize::new(min_width, min_height)));
    let _ = window.set_size(PhysicalSize::new(width, height));
    let _ = window.set_position(PhysicalPosition::new(next.x, next.y));
}
