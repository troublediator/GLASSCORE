mod audio;
mod autostart;
mod brightness;
mod commands;
mod desktop_overlay;
mod focus;
mod hotkeys;
mod island;
mod logutil;
mod media;
mod notifications;
mod perf;
mod process;
mod pure;
mod sampler;
mod settings;
mod single_instance;
mod state;
mod system;
mod tray;
mod util;

use std::fs;
use std::time::Instant;

use tauri::Manager;
use state::AppState;
use util::lock;

pub fn run() {
    if let Some(path) = self_check_path() {
        if let Err(err) = write_self_check(&path) {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(code) = volume_cli() {
        std::process::exit(code);
    }
    system::wait_for_predecessor();
    if !single_instance::claim() {
        std::process::exit(0);
    }
    let autostart_launch = std::env::args().any(|arg| arg == "--autostart");
    commands::attach(tauri::Builder::default())
        .setup(move |app| boot(app, autostart_launch))
        .build(tauri::generate_context!())
        .expect("GLASSCORE failed to start")
        .run(|app, event| {
            if let tauri::RunEvent::WindowEvent { label, event, .. } = event {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        let tray_ready = app
                            .try_state::<AppState>()
                            .is_some_and(|state| state.tray_ready.load(std::sync::atomic::Ordering::Relaxed));
                        api.prevent_close();
                        match pure::close_action(&label, tray_ready) {
                            pure::CloseAction::Hide => {
                                if let Some(window) = app.get_webview_window(&label) {
                                    let _ = window.hide();
                                }
                            }
                            pure::CloseAction::Quit => app.exit(0),
                        }
                    }
                    tauri::WindowEvent::Moved(position) if label == "island" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            *lock(&state.pending_pos) = Some((position.x, position.y, Instant::now()));
                        }
                    }
                    _ => {}
                }
            }
        });
}

fn boot(app: &mut tauri::App, autostart_launch: bool) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let dir = handle.path().app_config_dir()?;
    fs::create_dir_all(&dir)?;
    let path = dir.join("settings.json");
    let log_path = dir.join("glasscore.log");
    let events_path = dir.join("events.json");
    let loaded = settings::load_settings(&path);
    let overlay_widgets = loaded.desktop.widgets;
    if let Err(err) = autostart::set_enabled(loaded.general.start_with_windows) {
        logutil::log_line(&log_path, &err);
    }
    let audio = audio::AudioHandle::spawn();
    let media = media::MediaHandle::spawn();
    let hotkeys = hotkeys::HotkeyHandle::spawn(
        handle.clone(),
        loaded.shortcuts.clone(),
        loaded.island.enabled,
    )
    .map_err(std::io::Error::other)?;
    let startup_hotkey_error = hotkeys.startup_error();
    if let Some(err) = &startup_hotkey_error {
        logutil::log_line(&log_path, err);
    }
    let events = notifications::startup_log(
        &events_path,
        loaded.notifications.enabled,
        startup_hotkey_error.as_deref(),
    );
    app.manage(AppState {
        settings: std::sync::Mutex::new(loaded),
        path,
        log_path: log_path.clone(),
        events_path,
        events: std::sync::Mutex::new(events),
        flags: std::sync::Mutex::new(pure::ViewFlags::default()),
        hit_rect: std::sync::Mutex::new(state::HitRect::default()),
        dock_rects: std::sync::Mutex::new(Vec::new()),
        island_home: std::sync::Mutex::new(None),
        selected_session: std::sync::Mutex::new(None),
        pending_pos: std::sync::Mutex::new(None),
        autostart_launch,
        tray_ready: std::sync::atomic::AtomicBool::new(false),
        island_dragging: std::sync::atomic::AtomicBool::new(false),
        audio,
        media,
        hotkeys,
    });
    // Creating a webview pumps messages, so an earlier window can read state
    // while later ones are still being built. Finish startup state first.
    match tray::install(app) {
        Ok(()) => handle
            .state::<AppState>()
            .tray_ready
            .store(true, std::sync::atomic::Ordering::Relaxed),
        Err(err) => logutil::log_line(&log_path, &format!("Tray icon was not created: {err}")),
    }
    // Windows are declared with "create": false so no webview can invoke a
    // command before AppState is managed.
    for config in app.config().app.windows.clone() {
        if !config.create {
            tauri::WebviewWindowBuilder::from_config(&handle, &config)?.build()?;
        }
    }
    focus::fit_to_screen(&handle);
    island::place(&handle);
    if let Err(err) = desktop_overlay::place(&handle, overlay_widgets) {
        crate::logutil::log_line(&log_path, &err);
    }
    single_instance::listen(handle.clone());
    island::spawn(handle.clone());
    sampler::spawn(handle.clone());
    Ok(())
}

fn self_check_path() -> Option<std::path::PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--self-check" {
            return Some(std::path::PathBuf::from(
                args.next().unwrap_or_else(|| "self-check.json".into()),
            ));
        }
    }
    None
}

fn volume_cli() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match pure::parse_volume_cli(&args) {
        Ok(None) => None,
        Ok(Some(pure::VolumeCli::Get(path))) => Some(write_json(&path, &audio::get_volume())),
        Ok(Some(pure::VolumeCli::Set(level, path))) => {
            Some(write_json(&path, &audio::set_volume_and_read(level)))
        }
        Err(err) => {
            eprintln!("{err}");
            Some(2)
        }
    }
}

fn write_json(path: &str, value: &impl serde::Serialize) -> i32 {
    match serde_json::to_string_pretty(value) {
        Ok(text) => match fs::write(path, text + "\n") {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("{err}");
                1
            }
        },
        Err(err) => {
            eprintln!("{err}");
            1
        }
    }
}

fn write_self_check(path: &std::path::Path) -> Result<(), String> {
    let report = serde_json::json!({
        "audio": audio::probe(),
        "media": media::probe(),
        "brightness": brightness::list_monitors(),
        "perf": perf::probe(),
    });
    let text = serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
    }
    fs::write(path, text).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn configured_windows_wait_for_managed_state() {
        let config: tauri::Config =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("valid config");
        assert_eq!(config.app.windows.len(), 4);
        for window in &config.app.windows {
            assert!(!window.create, "{} is created before AppState exists", window.label);
        }
    }
}
