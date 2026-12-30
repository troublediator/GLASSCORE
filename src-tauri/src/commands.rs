use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::autostart;
use crate::brightness;
use crate::desktop_overlay;
use crate::island;
use crate::logutil::log_line;
use crate::notifications;
use crate::perf;
use crate::settings::{self, Settings};
use crate::state::{AppState, HitRect};
use crate::system;
use crate::util::lock;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiReady {
    show_main: bool,
    show_island: bool,
    show_topbar: bool,
    show_dock: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewFlagUpdate {
    #[serde(default)]
    performance_open: Option<bool>,
    #[serde(default)]
    island_expanded: Option<bool>,
}

#[derive(Deserialize)]
struct HitRectUpdate {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AboutInfo {
    version: String,
    name: String,
    os: String,
    arch: String,
    config_dir: String,
    log_path: String,
    repo: String,
}

#[tauri::command]
fn settings_get(state: State<AppState>) -> Settings {
    lock(&state.settings).clone()
}

#[tauri::command]
fn settings_set(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<Settings, String> {
    let mut next = settings::prepare_save(settings)?;
    let current = lock(&state.settings).clone();
    next.island.x = current.island.x;
    next.island.y = current.island.y;
    if next.shortcuts != current.shortcuts {
        state.hotkeys.apply(next.shortcuts.clone()).map_err(|err| {
            log_line(&state.log_path, &err);
            err
        })?;
    }
    if next.general.start_with_windows != current.general.start_with_windows {
        if let Err(err) = autostart::set_enabled(next.general.start_with_windows) {
            if next.shortcuts != current.shortcuts {
                let _ = state.hotkeys.apply(current.shortcuts.clone());
            }
            log_line(&state.log_path, &err);
            return Err(err);
        }
    }
    if let Err(err) = settings::save_settings(&state.path, &next) {
        if next.shortcuts != current.shortcuts {
            let _ = state.hotkeys.apply(current.shortcuts.clone());
        }
        if next.general.start_with_windows != current.general.start_with_windows {
            let _ = autostart::set_enabled(current.general.start_with_windows);
        }
        log_line(&state.log_path, &err);
        return Err(err);
    }
    *lock(&state.settings) = next.clone();
    state.hotkeys.set_enabled(next.island.enabled);
    if let (Some(show), Some(window)) = (
        crate::pure::island_visibility_change(current.island.enabled, next.island.enabled),
        app.get_webview_window("island"),
    ) {
        let _ = if show { window.show() } else { window.hide() };
    }
    let applied = desktop_overlay::apply(&app, &next);
    // The settings are already saved, so every window hears about them.
    let emitted = app.emit("settings-updated", next.clone()).map_err(|err| err.to_string());
    applied.and(emitted)?;
    Ok(next)
}

#[tauri::command]
fn ui_ready(app: AppHandle, window: WebviewWindow, state: State<AppState>) -> Result<UiReady, String> {
    let settings = lock(&state.settings).clone();
    let show_island = settings.island.enabled;
    let show_main = crate::pure::show_main_at_start(
        state.autostart_launch,
        settings.general.start_minimized,
        state.tray_ready.load(std::sync::atomic::Ordering::Relaxed),
    );
    let show_topbar = settings.desktop.enabled && settings.desktop.topbar;
    let show_dock = settings.desktop.enabled && settings.desktop.dock;
    if window.label() == "island" && show_island {
        window.show().map_err(|err| err.to_string())?;
    }
    if window.label() == "main" && show_main {
        window.show().map_err(|err| err.to_string())?;
    }
    if window.label() == "topbar" {
        if show_topbar {
            desktop_overlay::place(&app, settings.desktop.widgets)?;
            window.show().map_err(|err| err.to_string())?;
        } else {
            window.hide().map_err(|err| err.to_string())?;
        }
    }
    if window.label() == "dock" {
        if show_dock {
            desktop_overlay::place(&app, settings.desktop.widgets)?;
            window.show().map_err(|err| err.to_string())?;
        } else {
            window.hide().map_err(|err| err.to_string())?;
        }
    }
    Ok(UiReady {
        show_main,
        show_island,
        show_topbar,
        show_dock,
    })
}

#[tauri::command(async)]
fn audio_snapshot(state: State<AppState>) -> Result<crate::audio::AudioSnapshot, String> {
    state.audio.snapshot()
}

#[tauri::command(async)]
fn audio_peaks(state: State<AppState>) -> Result<crate::audio::AudioPeaks, String> {
    state.audio.peaks()
}

#[tauri::command]
fn audio_set_volume(state: State<AppState>, device_id: String, volume: f32) -> Result<(), String> {
    state.audio.set_volume(device_id, volume)
}

#[tauri::command]
fn audio_set_mute(state: State<AppState>, device_id: String, muted: bool) -> Result<(), String> {
    state.audio.set_mute(device_id, muted)
}

#[tauri::command]
fn audio_set_session_volume(state: State<AppState>, session_id: String, volume: f32) -> Result<(), String> {
    state.audio.set_session_volume(session_id, volume)
}

#[tauri::command]
fn audio_set_session_mute(state: State<AppState>, session_id: String, muted: bool) -> Result<(), String> {
    state.audio.set_session_mute(session_id, muted)
}

#[tauri::command(async)]
fn media_snapshot(state: State<AppState>) -> Result<crate::media::MediaSnapshot, String> {
    let selected = lock(&state.selected_session).clone();
    let snapshot = state.media.snapshot(selected.clone(), true)?;
    state.forget_ended_session(selected.as_deref(), &snapshot);
    Ok(snapshot)
}

#[tauri::command(async)]
fn media_transport(
    state: State<AppState>,
    command: String,
    session_id: Option<String>,
) -> Result<crate::media::MediaSnapshot, String> {
    let selected = session_id.or_else(|| lock(&state.selected_session).clone());
    // Transport does not pin a selection: ids include the title, so a pinned
    // id would go stale on the next track.
    let snapshot = state.media.transport(selected, command)?;
    state.forget_ended_session(pinned(&state).as_deref(), &snapshot);
    Ok(snapshot)
}

fn pinned(state: &AppState) -> Option<String> {
    lock(&state.selected_session).clone()
}

#[tauri::command(async)]
fn media_seek(state: State<AppState>, session_id: String, position_ms: u64) -> Result<(), String> {
    state.media.seek(session_id, position_ms)
}

#[tauri::command(async)]
fn media_select(state: State<AppState>, session_id: String) -> Result<crate::media::MediaSnapshot, String> {
    crate::pure::bounded_id(&session_id, "media session")?;
    *lock(&state.selected_session) = Some(session_id.clone());
    state.media.snapshot(Some(session_id), true)
}

#[tauri::command(async)]
fn brightness_list() -> brightness::BrightnessReport {
    brightness::list_monitors()
}

#[tauri::command(async)]
fn brightness_recheck() -> brightness::BrightnessReport {
    brightness::recheck()
}

#[tauri::command(async)]
fn brightness_set(monitor_id: String, percent: u32) -> Result<brightness::BrightnessReport, String> {
    brightness::set_brightness(&monitor_id, percent)
}

#[tauri::command]
fn set_view_flags(state: State<AppState>, flags: ViewFlagUpdate) {
    let mut current = lock(&state.flags);
    if let Some(value) = flags.performance_open {
        current.performance_open = value;
    }
    if let Some(value) = flags.island_expanded {
        current.island_expanded = value;
    }
}

#[tauri::command]
fn island_set_dragging(state: State<AppState>, dragging: bool) {
    state
        .island_dragging
        .store(dragging, std::sync::atomic::Ordering::Relaxed);
}

fn valid_hit_rect(rect: HitRectUpdate) -> Option<HitRect> {
    if ![rect.x, rect.y, rect.width, rect.height].iter().all(|value| value.is_finite()) {
        return None;
    }
    if rect.width < 0.0 || rect.height < 0.0 || rect.width > 4000.0 || rect.height > 4000.0 {
        return None;
    }
    Some(HitRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        ready: true,
    })
}

#[tauri::command]
fn island_set_hit_rect(state: State<AppState>, rect: HitRectUpdate) {
    if let Some(rect) = valid_hit_rect(rect) {
        *lock(&state.hit_rect) = rect;
    }
}

#[tauri::command]
fn dock_set_hit_rects(state: State<AppState>, rects: Vec<HitRectUpdate>) {
    // Any invalid region leaves the whole dock window clickable.
    let valid: Option<Vec<HitRect>> = if rects.len() > 4 {
        None
    } else {
        rects.into_iter().map(valid_hit_rect).collect()
    };
    *lock(&state.dock_rects) = valid.unwrap_or_default();
}

#[tauri::command]
fn island_reset_position(app: AppHandle) -> Result<(), String> {
    island::reset(&app)
}

#[tauri::command]
fn island_toggle(app: AppHandle, state: State<AppState>) -> Result<bool, String> {
    if !lock(&state.settings).island.enabled {
        return Err("The island is turned off in Settings.".into());
    }
    let window = app
        .get_webview_window("island")
        .ok_or_else(|| "The island window is missing.".to_string())?;
    let visible = window.is_visible().map_err(|err| err.to_string())?;
    if visible {
        window.hide().map_err(|err| err.to_string())?;
        Ok(false)
    } else {
        window.show().map_err(|err| err.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
fn notifications_list(state: State<AppState>) -> Vec<crate::state::AppEvent> {
    lock(&state.events).clone()
}

#[tauri::command]
fn notifications_clear(app: AppHandle) -> Vec<crate::state::AppEvent> {
    notifications::clear(&app)
}

#[tauri::command]
fn system_open(target: String) -> Result<(), String> {
    system::open_target(&target)
}

#[tauri::command]
fn system_lock() -> Result<(), String> {
    system::lock_workstation()
}

#[tauri::command]
fn desktop_overlay_toggle(app: AppHandle) -> Result<bool, String> {
    desktop_overlay::toggle(&app)
}

#[tauri::command]
fn window_open_main(app: AppHandle, page: String) -> Result<(), String> {
    if !matches!(
        page.as_str(),
        "overview" | "music" | "audio" | "display" | "performance" | "notifications" | "settings"
    ) {
        return Err("Unknown GLASSCORE page.".into());
    }
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "The control center window is missing.".to_string())?;
    crate::focus::reveal(&window);
    app.emit("navigate", page).map_err(|err| err.to_string())
}

#[tauri::command]
fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|err| err.to_string())
}

#[tauri::command]
fn window_hide(app: AppHandle, window: WebviewWindow, state: State<AppState>) -> Result<(), String> {
    let tray_ready = state.tray_ready.load(std::sync::atomic::Ordering::Relaxed);
    match crate::pure::close_action(window.label(), tray_ready) {
        crate::pure::CloseAction::Hide => window.hide().map_err(|err| err.to_string()),
        crate::pure::CloseAction::Quit => {
            app.exit(0);
            Ok(())
        }
    }
}

#[tauri::command]
fn app_restart(app: AppHandle) -> Result<(), String> {
    system::restart_current_process()?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn app_quit(app: AppHandle) {
    app.exit(0);
}

pub fn attach(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.invoke_handler(tauri::generate_handler![
        about_info,
        app_quit,
        desktop_overlay_toggle,
        dock_set_hit_rects,
        app_restart,
        audio_peaks,
        audio_set_mute,
        audio_set_session_mute,
        audio_set_session_volume,
        audio_set_volume,
        audio_snapshot,
        brightness_list,
        brightness_recheck,
        brightness_set,
        island_reset_position,
        island_set_dragging,
        island_set_hit_rect,
        island_toggle,
        media_seek,
        media_select,
        media_snapshot,
        media_transport,
        notifications_clear,
        notifications_list,
        set_view_flags,
        settings_get,
        settings_set,
        system_lock,
        system_open,
        ui_ready,
        window_hide,
        window_minimize,
        window_open_main,
    ])
}

#[tauri::command]
fn about_info(app: AppHandle, state: State<AppState>) -> AboutInfo {
    let config_dir = state
        .path
        .parent()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    AboutInfo {
        version: app.package_info().version.to_string(),
        name: app.package_info().name.clone(),
        os: perf::os_version(),
        arch: std::env::consts::ARCH.into(),
        config_dir,
        log_path: state.log_path.display().to_string(),
        repo: system::REPO_URL.into(),
    }
}
