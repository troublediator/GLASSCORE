use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::audio::AudioHandle;
use crate::hotkeys::HotkeyHandle;
use crate::media::MediaHandle;
use crate::pure::ViewFlags;
use crate::settings::Settings;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEvent {
    pub id: u64,
    pub at_ms: u64,
    pub level: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub ready: bool,
}

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub path: PathBuf,
    pub log_path: PathBuf,
    pub events_path: PathBuf,
    pub events: Mutex<Vec<AppEvent>>,
    pub flags: Mutex<ViewFlags>,
    pub hit_rect: Mutex<HitRect>,
    pub dock_rects: Mutex<Vec<HitRect>>,
    /// Default spot the island was put on, until the user drags it away.
    pub island_home: Mutex<Option<(i32, i32)>>,
    pub selected_session: Mutex<Option<String>>,
    pub pending_pos: Mutex<Option<(i32, i32, Instant)>>,
    pub autostart_launch: bool,
    pub tray_ready: AtomicBool,
    pub island_dragging: AtomicBool,
    pub audio: AudioHandle,
    pub media: MediaHandle,
    pub hotkeys: HotkeyHandle,
}

impl AppState {
    pub fn forget_ended_session(&self, asked: Option<&str>, snapshot: &crate::media::MediaSnapshot) {
        let Some(asked) = asked else { return };
        let ids: Vec<&str> = snapshot.sessions.iter().map(|session| session.id.as_str()).collect();
        let next = crate::pure::find_media_session(&ids, asked).map(|index| ids[index]);
        if next == Some(asked) {
            return;
        }
        let mut selected = crate::util::lock(&self.selected_session);
        if selected.as_deref() == Some(asked) {
            *selected = next.map(str::to_string);
        }
    }
}
