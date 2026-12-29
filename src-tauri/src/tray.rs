use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager};

use crate::system;
use crate::desktop_overlay;

fn tray_err(err: tauri::Error) -> String {
    err.to_string()
}

pub fn install(app: &App) -> Result<(), String> {
    let open = MenuItem::with_id(app, "open", "Open GLASSCORE", true, None::<&str>).map_err(tray_err)?;
    let island = MenuItem::with_id(app, "island", "Show/Hide Island", true, None::<&str>).map_err(tray_err)?;
    let center = MenuItem::with_id(app, "center", "Control Center", true, None::<&str>).map_err(tray_err)?;
    let desktop = MenuItem::with_id(app, "desktop", "Toggle Desktop Overlay", true, None::<&str>).map_err(tray_err)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>).map_err(tray_err)?;
    let restart = MenuItem::with_id(app, "restart", "Restart", true, None::<&str>).map_err(tray_err)?;
    let exit = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>).map_err(tray_err)?;
    let separator = PredefinedMenuItem::separator(app).map_err(tray_err)?;
    let menu = Menu::with_items(
        app,
        &[&open, &island, &center, &desktop, &settings, &separator, &restart, &exit],
    )
    .map_err(tray_err)?;
    let icon = Image::from_bytes(include_bytes!("../icons/icon.png")).map_err(tray_err)?;
    TrayIconBuilder::with_id("tray")
        .icon(icon)
        .menu(&menu)
        .tooltip("GLASSCORE")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" | "center" => show_main(app, "overview"),
            "settings" => show_main(app, "settings"),
            "island" => toggle_island(app),
            "desktop" => {
                if let Err(err) = desktop_overlay::toggle(app) {
                    if let Some(state) = app.try_state::<crate::state::AppState>() {
                        crate::logutil::log_line(&state.log_path, &err);
                    }
                }
            },
            "restart" => {
                match system::restart_current_process() {
                    Ok(()) => app.exit(0),
                    Err(err) => {
                        if let Some(state) = app.try_state::<crate::state::AppState>() {
                            crate::logutil::log_line(&state.log_path, &err);
                        }
                        crate::notifications::record(app, "warn", "Restart failed", &err);
                    }
                }
            }
            "exit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle(), "overview");
            }
        })
        .build(app)
        .map_err(|err| err.to_string())?;
    Ok(())
}

fn show_main(app: &AppHandle, page: &str) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    crate::focus::reveal(&window);
    let _ = app.emit("navigate", page);
}

fn toggle_island(app: &AppHandle) {
    let Some(window) = app.get_webview_window("island") else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        crate::focus::reveal(&window);
    }
}
