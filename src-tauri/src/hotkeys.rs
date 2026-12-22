use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW, TranslateMessage, MSG,
    PM_NOREMOVE, WM_APP, WM_HOTKEY,
};
use windows::Win32::Foundation::{LPARAM, WPARAM};

use crate::pure::{modifier_mask, parse_shortcut, virtual_key};
use crate::settings::Shortcuts;

struct Apply {
    shortcuts: Shortcuts,
    reply: Sender<Result<(), String>>,
}

#[derive(Clone)]
pub struct HotkeyHandle {
    tx: Sender<Apply>,
    thread_id: u32,
    enabled: Arc<AtomicBool>,
}

impl HotkeyHandle {
    pub fn spawn(app: AppHandle, initial: Shortcuts, island_enabled: bool) -> Result<Self, String> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (tx, rx) = mpsc::channel();
        let enabled = Arc::new(AtomicBool::new(island_enabled));
        let enabled_thread = enabled.clone();
        thread::Builder::new()
            .name("glasscore-hotkeys".into())
            .spawn(move || hotkey_loop(app, initial, enabled_thread, ready_tx, rx))
            .map_err(|err| err.to_string())?;
        let thread_id = ready_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "The hotkey thread did not start.".to_string())?;
        Ok(Self {
            tx,
            thread_id,
            enabled,
        })
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn apply(&self, shortcuts: Shortcuts) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(Apply {
                shortcuts,
                reply: reply_tx,
            })
            .map_err(|_| "The hotkey service stopped.".to_string())?;
        unsafe {
            PostThreadMessageW(self.thread_id, WM_APP, WPARAM(0), LPARAM(0))
                .map_err(|err| format!("Could not update shortcuts: {err}"))?;
        }
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "Updating shortcuts timed out.".to_string())?
    }
}

fn hotkey_loop(
    app: AppHandle,
    initial: Shortcuts,
    enabled: Arc<AtomicBool>,
    ready: Sender<u32>,
    rx: mpsc::Receiver<Apply>,
) {
    unsafe {
        let mut warmup = MSG::default();
        let _ = PeekMessageW(&mut warmup, None, 0, 0, PM_NOREMOVE);
        let _ = ready.send(GetCurrentThreadId());
        let mut current = initial;
        if let Err(err) = register_both(&current) {
            crate::notifications::record(&app, "warn", "Shortcut not registered", &err);
            let _ = app.emit("toast", format!("Shortcut was not registered: {err}"));
        }
        loop {
            let mut message = MSG::default();
            if !GetMessageW(&mut message, None, 0, 0).as_bool() {
                break;
            }
            if message.message == WM_HOTKEY {
                match message.wParam.0 as i32 {
                    1 => toggle_island(&app, &enabled),
                    2 => show_center(&app),
                    _ => {}
                }
            } else if message.message == WM_APP {
                if let Ok(apply) = rx.try_recv() {
                    unregister_both();
                    match register_both(&apply.shortcuts) {
                        Ok(()) => {
                            current = apply.shortcuts;
                            let _ = apply.reply.send(Ok(()));
                        }
                        Err(err) => {
                            let _ = register_both(&current);
                            let _ = apply.reply.send(Err(err));
                        }
                    }
                }
            }
            let _ = TranslateMessage(&message);
            let _ = DispatchMessageW(&message);
        }
    }
}

fn register_both(shortcuts: &Shortcuts) -> Result<(), String> {
    register(1, &shortcuts.toggle_island)?;
    if let Err(err) = register(2, &shortcuts.open_center) {
        let _ = unsafe { UnregisterHotKey(None, 1) };
        return Err(err);
    }
    Ok(())
}

fn register(id: i32, shortcut: &str) -> Result<(), String> {
    let parsed = parse_shortcut(shortcut)?;
    let vk = virtual_key(&parsed.key).ok_or_else(|| "That shortcut key is not supported.".to_string())?;
    unsafe {
        RegisterHotKey(
            None,
            id,
            HOT_KEY_MODIFIERS(modifier_mask(&parsed)),
            u32::from(vk),
        )
        .map_err(|err| format!("Windows did not register {shortcut}: {err}"))
    }
}

fn unregister_both() {
    unsafe {
        let _ = UnregisterHotKey(None, 1);
        let _ = UnregisterHotKey(None, 2);
    }
}

fn toggle_island(app: &AppHandle, enabled: &AtomicBool) {
    if !enabled.load(Ordering::Relaxed) {
        let _ = app.emit("toast", "The island is turned off in Settings.");
        return;
    }
    let Some(window) = app.get_webview_window("island") else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn show_center(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
    let _ = app.emit("navigate", "overview");
}
