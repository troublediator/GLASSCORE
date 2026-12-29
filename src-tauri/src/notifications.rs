use std::fs;
use std::path::Path;

use tauri::{AppHandle, Emitter, Manager};

use crate::logutil::now_ms;
use crate::state::{AppEvent, AppState};
use crate::util::lock;

pub fn load(path: &Path) -> Vec<AppEvent> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    serde_json::from_str(text).unwrap_or_default()
}

pub fn save(path: &Path, events: &[AppEvent]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(events) {
        let _ = fs::write(path, text);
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
    let id = events.iter().map(|event| event.id).max().unwrap_or(0) + 1;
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
    events.truncate(80);
    let snapshot = events.clone();
    drop(events);
    save(&state.events_path, &snapshot);
    let _ = app.emit("notifications", snapshot);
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
    fn bom_prefixed_event_log_still_loads() {
        let path = std::env::temp_dir().join("glasscore-events-bom.json");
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
