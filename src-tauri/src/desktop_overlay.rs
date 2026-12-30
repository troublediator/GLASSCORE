use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

use crate::settings::{self, Settings};
use crate::state::AppState;
use crate::util::lock;

pub const TOPBAR_HEIGHT: f64 = 44.0;
const DOCK_WIDTH: f64 = 760.0;
// Tall enough for the rendered dock, widget strip and window padding.
const DOCK_HEIGHT_WIDGETS: f64 = 176.0;
const DOCK_HEIGHT_COMPACT: f64 = 96.0;
const DOCK_MARGIN: f64 = 10.0;

fn dock_height(widgets_enabled: bool) -> f64 {
    if widgets_enabled { DOCK_HEIGHT_WIDGETS } else { DOCK_HEIGHT_COMPACT }
}

/// Primary work area and scale, used to notice display changes.
pub fn layout_key(app: &AppHandle) -> Option<(i32, i32, u32, u32, u64)> {
    let monitor = app.get_webview_window("main")?.primary_monitor().ok()??;
    let area = monitor.work_area();
    Some((area.position.x, area.position.y, area.size.width, area.size.height, monitor.scale_factor().to_bits()))
}

/// Re-place the overlay after the resolution, scale or taskbar changed.
pub fn relayout(app: &AppHandle) {
    crate::island::follow_topbar(app);
    let state = app.state::<AppState>();
    let desktop = lock(&state.settings).desktop.clone();
    if desktop.enabled {
        if let Err(err) = place(app, desktop.widgets) {
            crate::logutil::log_line(&state.log_path, &err);
        }
    }
}

pub fn place(app: &AppHandle, widgets_enabled: bool) -> Result<(), String> {
    let reference = app
        .get_webview_window("main")
        .or_else(|| app.get_webview_window("topbar"))
        .ok_or_else(|| "No desktop window is available to locate the primary monitor.".to_string())?;
    let monitor = reference
        .primary_monitor()
        .map_err(|err| err.to_string())?
        .or(reference.current_monitor().map_err(|err| err.to_string())?)
        .ok_or_else(|| "No monitor is available for the desktop overlay.".to_string())?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor();

    if let Some(topbar) = app.get_webview_window("topbar") {
        topbar
            .set_size(PhysicalSize::new(
                area.size.width,
                (TOPBAR_HEIGHT * scale).round().max(1.0) as u32,
            ))
            .map_err(|err| err.to_string())?;
        topbar
            .set_position(PhysicalPosition::new(area.position.x, area.position.y))
            .map_err(|err| err.to_string())?;
    }

    if let Some(dock) = app.get_webview_window("dock") {
        let width = (DOCK_WIDTH * scale).round().max(1.0).min(area.size.width as f64) as u32;
        let requested_height = dock_height(widgets_enabled);
        let height = (requested_height * scale).round().max(1.0).min(area.size.height as f64) as u32;
        let margin = ((DOCK_MARGIN * scale).round() as u32).min(area.size.height.saturating_sub(height)) as i32;
        let x = area.position.x + (area.size.width as i32 - width as i32) / 2;
        let y = area.position.y + area.size.height as i32 - height as i32 - margin;
        dock.set_size(PhysicalSize::new(width, height))
            .map_err(|err| err.to_string())?;
        dock.set_position(PhysicalPosition::new(x, y))
            .map_err(|err| err.to_string())?;
    }

    Ok(())
}

pub fn apply(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    crate::island::follow_topbar(app);
    if settings.desktop.enabled {
        place(app, settings.desktop.widgets)?;
    }
    for (label, enabled) in [
        ("topbar", settings.desktop.enabled && settings.desktop.topbar),
        ("dock", settings.desktop.enabled && settings.desktop.dock),
    ] {
        if let Some(window) = app.get_webview_window(label) {
            if enabled {
                window.show().map_err(|err| err.to_string())?;
            } else {
                window.hide().map_err(|err| err.to_string())?;
            }
        }
    }
    Ok(())
}

pub fn toggle(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<AppState>();
    let mut next = lock(&state.settings).clone();
    next.desktop.enabled = !next.desktop.enabled;
    let next = settings::prepare_save(next)?;
    settings::save_settings(&state.path, &next)?;
    *lock(&state.settings) = next.clone();
    let applied = apply(app, &next);
    let emitted = app.emit("settings-updated", next.clone()).map_err(|err| err.to_string());
    applied.and(emitted)?;
    Ok(next.desktop.enabled)
}
