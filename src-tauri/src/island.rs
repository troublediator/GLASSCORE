use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW,
};

use crate::pure::{clamp_island_origin, default_island_position, ScreenRect};
use crate::settings;
use crate::state::{AppState, HitRect};
use crate::util::lock;

pub fn place(app: &AppHandle) {
    let Some(window) = app.get_webview_window("island") else {
        return;
    };
    let state = app.state::<AppState>();
    let saved = lock(&state.settings).clone();
    *lock(&state.island_home) = None;
    let size = window.outer_size().unwrap_or(tauri::PhysicalSize::new(480, 380));
    let width = size.width as i32;
    let monitors = window.available_monitors().unwrap_or_default();
    let rects = work_areas(&monitors);
    let height = size.height as i32;
    let (x, y) = match (saved.island.x, saved.island.y) {
        (Some(x), Some(y)) if !is_home(&window, width, (x, y)) => {
            clamp_island_origin(x, y, width, height, &rects)
        }
        _ => {
            let home = fallback_position(&window, width, topbar_shown(&saved));
            *lock(&state.island_home) = Some(home);
            home
        }
    };
    let _ = window.set_position(PhysicalPosition::new(x, y));
    mark_tool_window(&window);
}

fn topbar_shown(settings: &settings::Settings) -> bool {
    settings.desktop.enabled && settings.desktop.topbar
}

/// Placing the island saves its position, so an untouched island is
/// recognized by sitting on one of its two default spots.
fn is_home(window: &WebviewWindow, width: i32, at: (i32, i32)) -> bool {
    at == fallback_position(window, width, false) || at == fallback_position(window, width, true)
}

/// Move an untouched island clear of the top bar, or back up without it.
pub fn follow_topbar(app: &AppHandle) {
    let Some(window) = app.get_webview_window("island") else {
        return;
    };
    let state = app.state::<AppState>();
    if lock(&state.island_home).is_none() {
        return;
    }
    let Ok(size) = window.outer_size() else {
        return;
    };
    let shown = topbar_shown(&lock(&state.settings));
    let (x, y) = fallback_position(&window, size.width as i32, shown);
    *lock(&state.island_home) = Some((x, y));
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

fn work_areas(monitors: &[tauri::Monitor]) -> Vec<ScreenRect> {
    monitors
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            ScreenRect {
                x: area.position.x,
                y: area.position.y,
                w: area.size.width as i32,
                h: area.size.height as i32,
            }
        })
        .filter(|area| area.w > 0 && area.h > 0)
        .collect()
}

fn mark_tool_window(window: &WebviewWindow) {
    let Ok(foreign) = window.hwnd() else {
        return;
    };
    let hwnd = windows::Win32::Foundation::HWND(foreign.0 as *mut std::ffi::c_void);
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next = (style & !(WS_EX_APPWINDOW.0 as isize)) | (WS_EX_TOOLWINDOW.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
    }
}

pub fn reset(app: &AppHandle) -> Result<(), String> {
    let Some(window) = app.get_webview_window("island") else {
        return Err("The island window is missing.".into());
    };
    let size = window.outer_size().map_err(|err| err.to_string())?;
    let shown = topbar_shown(&lock(&app.state::<AppState>().settings));
    let (x, y) = fallback_position(&window, size.width as i32, shown);
    *lock(&app.state::<AppState>().island_home) = Some((x, y));
    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|err| err.to_string())?;
    let state = app.state::<AppState>();
    let mut settings = lock(&state.settings);
    settings.island.x = None;
    settings.island.y = None;
    settings::save_settings(&state.path, &settings)
}

fn fallback_position(window: &WebviewWindow, width: i32, below_topbar: bool) -> (i32, i32) {
    let Ok(Some(monitor)) = window.primary_monitor() else {
        return (80, 24);
    };
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let topbar = if below_topbar {
        (crate::desktop_overlay::TOPBAR_HEIGHT * scale).round() as i32
    } else {
        0
    };
    // `.island-root` pads the card 10px below the window edge.
    let margin = crate::pure::island_top_margin((16.0 * scale) as i32, topbar, (10.0 * scale) as i32);
    default_island_position(
        ScreenRect {
            x: area.position.x,
            y: area.position.y,
            w: area.size.width as i32,
            h: area.size.height as i32,
        },
        width,
        margin,
    )
}

pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("glasscore-island".into())
        .spawn(move || {
            let mut ignoring = true;
            let mut applied = false;
            let mut dock_ignoring: Option<bool> = None;
            loop {
                let dock_visible = update_dock_hit(&app, &mut dock_ignoring);
                let Some(window) = app.get_webview_window("island") else {
                    thread::sleep(Duration::from_millis(400));
                    continue;
                };
                let visible = window.is_visible().unwrap_or(false);
                if !visible {
                    thread::sleep(Duration::from_millis(if dock_visible { 32 } else { 400 }));
                    applied = false;
                    continue;
                }
                let state = app.state::<AppState>();
                flush_position(&window, &state);
                let click_through = lock(&state.settings).island.click_through;
                let rect = *lock(&state.hit_rect);
                let mut dragging = state.island_dragging.load(std::sync::atomic::Ordering::Relaxed);
                if dragging && !primary_button_down() {
                    state.island_dragging.store(false, std::sync::atomic::Ordering::Relaxed);
                    dragging = false;
                }
                let should_ignore = if dragging || !click_through || !rect.ready || rect.width < 2.0 || rect.height < 2.0 {
                    false
                } else {
                    !cursor_over(&window, rect, !ignoring)
                };
                if !applied || should_ignore != ignoring {
                    let _ = window.set_ignore_cursor_events(should_ignore);
                    ignoring = should_ignore;
                    applied = true;
                }
                thread::sleep(Duration::from_millis(32));
            }
        })
        .ok();
}

/// Let clicks in the empty space around the dock reach the windows below.
fn update_dock_hit(app: &AppHandle, ignoring: &mut Option<bool>) -> bool {
    let Some(window) = app.get_webview_window("dock") else {
        return false;
    };
    if !window.is_visible().unwrap_or(false) {
        *ignoring = None;
        return false;
    }
    let rects = lock(&app.state::<AppState>().dock_rects).clone();
    let should_ignore = match cursor_in(&window) {
        Some((x, y)) if !rects.is_empty() => {
            let scale = window.scale_factor().unwrap_or(1.0);
            let pad = if *ignoring == Some(false) { 8.0 } else { 0.0 };
            let scaled: Vec<_> = rects
                .iter()
                .map(|r| (r.x * scale, r.y * scale, r.width * scale, r.height * scale))
                .collect();
            !crate::pure::hits_any(&scaled, x, y, pad)
        }
        _ => false,
    };
    if *ignoring != Some(should_ignore) {
        let _ = window.set_ignore_cursor_events(should_ignore);
        *ignoring = Some(should_ignore);
    }
    true
}

fn cursor_in(window: &WebviewWindow) -> Option<(f64, f64)> {
    let hwnd = windows::Win32::Foundation::HWND(window.hwnd().ok()?.0 as *mut std::ffi::c_void);
    unsafe {
        let mut point = POINT { x: 0, y: 0 };
        GetCursorPos(&mut point).ok()?;
        ScreenToClient(hwnd, &mut point)
            .as_bool()
            .then_some((point.x as f64, point.y as f64))
    }
}

fn flush_position(window: &WebviewWindow, state: &AppState) {
    let pending = *lock(&state.pending_pos);
    let Some((raw_x, raw_y, at)) = pending else {
        return;
    };
    if at.elapsed() < Duration::from_millis(350) {
        return;
    }
    let size = window.outer_size().unwrap_or(tauri::PhysicalSize::new(480, 380));
    let monitors = window.available_monitors().unwrap_or_default();
    let rects = work_areas(&monitors);
    let shown = topbar_shown(&lock(&state.settings));
    let home = fallback_position(window, size.width as i32, shown);
    let live = window.outer_position().map_or((raw_x, raw_y), |at| (at.x, at.y));
    let stays_home = {
        let mut tracked = lock(&state.island_home);
        *tracked = crate::pure::track_home(*tracked, live, home);
        tracked.is_some()
    };
    let (x, y) = if stays_home {
        home
    } else if rects.is_empty() {
        (raw_x, raw_y)
    } else {
        clamp_island_origin(raw_x, raw_y, size.width as i32, size.height as i32, &rects)
    };
    if (x, y) != (raw_x, raw_y) {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    {
        let mut pending = lock(&state.pending_pos);
        // Keep a newer move that arrived while this one was being handled.
        if pending.is_some_and(|(_, _, latest)| latest == at) {
            *pending = None;
        }
    }
    // An untouched island keeps no coordinates, so it is placed afresh on
    // the next start even if the display changed in between.
    let (next_x, next_y) = if stays_home { (None, None) } else { (Some(x), Some(y)) };
    let mut settings = lock(&state.settings);
    if settings.island.x == next_x && settings.island.y == next_y {
        return;
    }
    settings.island.x = next_x;
    settings.island.y = next_y;
    if let Err(err) = settings::save_settings(&state.path, &settings) {
        crate::logutil::log_line(&state.log_path, &err);
    }
}

fn primary_button_down() -> bool {
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 }
}

fn cursor_over(window: &WebviewWindow, rect: HitRect, inflate: bool) -> bool {
    let scale = window.scale_factor().unwrap_or(1.0);
    let pad = if inflate { 8.0 } else { 0.0 };
    let left = rect.x * scale - pad;
    let top = rect.y * scale - pad;
    let right = (rect.x + rect.width) * scale + pad;
    let bottom = (rect.y + rect.height) * scale + pad;
    let Ok(foreign) = window.hwnd() else {
        return true;
    };
    let hwnd = windows::Win32::Foundation::HWND(foreign.0 as *mut std::ffi::c_void);
    unsafe {
        let mut point = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut point).is_err() {
            return true;
        }
        if !ScreenToClient(hwnd, &mut point).as_bool() {
            return true;
        }
        (point.x as f64) >= left
            && (point.x as f64) <= right
            && (point.y as f64) >= top
            && (point.y as f64) <= bottom
    }
}

