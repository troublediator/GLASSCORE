use std::fs;
use std::path::Path;

use tauri::{AppHandle, Emitter, Manager};

use crate::logutil::now_ms;
use crate::state::{AppEvent, AppState};
use crate::util::lock;

const MAX_EVENTS: usize = 80;

pub fn load(path: &Path) -> Vec<AppEvent> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut events: Vec<AppEvent> = serde_json::from_str(text).unwrap_or_default();
    events.truncate(MAX_EVENTS);
    events
}

pub fn save(path: &Path, events: &[AppEvent]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(events) {
        let _ = crate::settings::write_atomic(path, &text);
    }
}

pub fn record(app: &AppHandle, level: &str, title: &str, body: &str) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if !lock(&state.settings).notifications.enabled {
        return;
    }
    let mut events = lock(&state.events);
    push(&mut events, level, title, body);
    let snapshot = events.clone();
    // Save under the lock so an older snapshot cannot overwrite a newer one.
    save(&state.events_path, &snapshot);
    drop(events);
    let _ = app.emit("notifications", snapshot);
}

/// The event log a starting app hands to its windows. Creating a webview
/// pumps messages, so these entries must exist before the first window does.
pub fn startup_log(path: &Path, enabled: bool, hotkey_error: Option<&str>) -> Vec<AppEvent> {
    let mut events = load(path);
    if enabled {
        push(&mut events, "info", "GLASSCORE started", "The control center is running.");
        if let Some(err) = hotkey_error {
            push(&mut events, "warn", "Shortcut not registered", err);
        }
        save(path, &events);
    }
    events
}

fn push(events: &mut Vec<AppEvent>, level: &str, title: &str, body: &str) {
    let id = events.iter().map(|event| event.id).max().unwrap_or(0).saturating_add(1);
    events.insert(
        0,
        AppEvent {
            id,
            at_ms: now_ms(),
            level: level.to_string(),
            title: title.to_string(),
            body: body.to_string(),
        },
    );
    events.truncate(MAX_EVENTS);
}

pub fn clear(app: &AppHandle) -> Vec<AppEvent> {
    let state = app.state::<AppState>();
    let mut events = lock(&state.events);
    events.clear();
    save(&state.events_path, &events);
    let snapshot = events.clone();
    drop(events);
    let _ = app.emit("notifications", snapshot.clone());
    snapshot
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_entries_are_in_the_initial_log() {
        let path = std::env::temp_dir().join(format!("glasscore-events-start-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert!(startup_log(&path, false, Some("taken")).is_empty());
        let events = startup_log(&path, true, Some("taken"));
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].title, "Shortcut not registered");
        assert_eq!(events[1].title, "GLASSCORE started");
        assert_eq!(startup_log(&path, true, None)[0].id, 3);
        assert_eq!(load(&path).len(), 3);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn bom_prefixed_event_log_still_loads() {
        let path = std::env::temp_dir().join(format!("glasscore-events-bom-{}.json", std::process::id()));
        std::fs::write(
            &path,
            "\u{feff}[{\"id\":1,\"atMs\":5,\"level\":\"info\",\"title\":\"Hi\",\"body\":\"There\"}]",
        )
        .unwrap();
        let events = load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Hi");
        assert_eq!(events[0].body, "There");
    }
}
