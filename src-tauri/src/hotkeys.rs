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
    startup_error: Option<String>,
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
        let (thread_id, startup_error) = ready_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "The hotkey thread did not start.".to_string())?;
        Ok(Self {
            tx,
            thread_id,
            enabled,
            startup_error,
        })
    }

    /// Registration failure at startup. Reported by the caller once AppState exists.
    pub fn startup_error(&self) -> Option<String> {
        self.startup_error.clone()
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
    ready: Sender<(u32, Option<String>)>,
    rx: mpsc::Receiver<Apply>,
) {
    unsafe {
        let mut warmup = MSG::default();
        let _ = PeekMessageW(&mut warmup, None, 0, 0, PM_NOREMOVE);
        let mut current = initial;
        let startup_error = register_both(&current).err();
        let _ = ready.send((GetCurrentThreadId(), startup_error));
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
        crate::focus::reveal(&window);
    }
}

fn show_center(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    crate::focus::reveal(&window);
    let _ = app.emit("navigate", "overview");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use windows::Win32::UI::WindowsAndMessaging::PM_REMOVE;

    static HOTKEYS: Mutex<()> = Mutex::new(());

    struct Released(i32);

    impl Drop for Released {
        fn drop(&mut self) {
            unsafe {
                let _ = UnregisterHotKey(None, self.0);
            }
        }
    }

    #[test]
    fn windows_accepts_a_shortcut_and_rejects_a_second_claim() {
        let _guard = HOTKEYS.lock().expect("hotkey test lock");
        let first = register(81, "Ctrl+Alt+Shift+F12").expect("Windows accepts a free shortcut");
        let _release = Released(81);
        let _ = first;
        let second = register(82, "Ctrl+Alt+Shift+F12");
        if second.is_ok() {
            unsafe {
                let _ = UnregisterHotKey(None, 82);
            }
        }
        assert!(second.is_err(), "the same keys cannot be registered twice");
        let message = second.unwrap_err();
        assert!(message.contains("F12"), "{message}");
    }

    #[test]
    fn a_rejected_second_shortcut_releases_the_first() {
        let _guard = HOTKEYS.lock().expect("hotkey test lock");
        let held = register(83, "Ctrl+Alt+Shift+F10").expect("placeholder shortcut");
        let _release_held = Released(83);
        let _ = held;
        let shortcuts = Shortcuts {
            toggle_island: "Ctrl+Alt+Shift+F9".into(),
            open_center: "Ctrl+Alt+Shift+F10".into(),
        };
        let err = register_both(&shortcuts).expect_err("the second shortcut is already taken");
        assert!(err.contains("F10"), "{err}");
        let recovered = register(84, "Ctrl+Alt+Shift+F9").expect("the first shortcut was released");
        let _release_recovered = Released(84);
        let _ = recovered;
    }

    #[test]
    fn a_pressed_chord_reaches_the_registered_shortcut() {
        let _guard = HOTKEYS.lock().expect("hotkey test lock");
        let mut warmup = MSG::default();
        let _ = unsafe { PeekMessageW(&mut warmup, None, 0, 0, PM_NOREMOVE) };
        register(85, "Ctrl+Alt+Shift+F8").expect("Windows accepts F8");
        let _release = Released(85);
        unsafe {
            use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP};
            let down = KEYBD_EVENT_FLAGS(0);
            let up = KEYEVENTF_KEYUP;
            for vk in [0x11u8, 0x12, 0x10, 0x77] {
                keybd_event(vk, 0, down, 0);
            }
            for vk in [0x77u8, 0x10, 0x12, 0x11] {
                keybd_event(vk, 0, up, 0);
            }
        }
        let started = std::time::Instant::now();
        let mut found = false;
        while started.elapsed() < Duration::from_secs(2) {
            let mut message = MSG::default();
            let pending = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) };
            if pending.as_bool() && message.message == WM_HOTKEY && message.wParam.0 == 85 {
                found = true;
                break;
            }
            if !pending.as_bool() {
                thread::sleep(Duration::from_millis(15));
            }
        }
        assert!(found, "pressing Ctrl+Alt+Shift+F8 did not deliver the registered hotkey");
    }
}
