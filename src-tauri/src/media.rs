use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use base64::Engine;
use serde::Serialize;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

use crate::pure::bounded_id;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSessionInfo {
    pub id: String,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub status: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
    pub art: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSnapshot {
    pub sessions: Vec<MediaSessionInfo>,
    pub current_id: Option<String>,
    pub detail: String,
}

impl MediaSnapshot {
    fn empty(detail: String) -> Self {
        Self {
            sessions: Vec::new(),
            current_id: None,
            detail,
        }
    }
}

enum Cmd {
    Snapshot(Option<String>, bool, Sender<MediaSnapshot>),
    Transport(Option<String>, String, Sender<Result<MediaSnapshot, String>>),
    Seek(String, u64, Sender<Result<(), String>>),
}

#[derive(Clone)]
pub struct MediaHandle {
    tx: Sender<Cmd>,
}

impl MediaHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("glasscore-media".into())
            .spawn(move || {
                ensure_winrt();
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        Cmd::Snapshot(selected, art, reply) => {
                            let _ = reply.send(read_snapshot(selected.as_deref(), art));
                        }
                        Cmd::Transport(selected, command, reply) => {
                            let _ = reply.send(transport(selected.as_deref(), &command));
                        }
                        Cmd::Seek(id, position, reply) => {
                            let _ = reply.send(seek(&id, position));
                        }
                    }
                }
            })
            .ok();
        Self { tx }
    }

    pub fn snapshot(&self, selected: Option<String>, include_art: bool) -> Result<MediaSnapshot, String> {
        self.call(|reply| Cmd::Snapshot(selected, include_art, reply))
    }

    pub fn transport(&self, selected: Option<String>, command: String) -> Result<MediaSnapshot, String> {
        validate_command(&command)?;
        if let Some(id) = &selected {
            bounded_id(id, "media session")?;
        }
        self.call(|reply| Cmd::Transport(selected, command, reply))?
    }

    pub fn seek(&self, id: String, position_ms: u64) -> Result<(), String> {
        bounded_id(&id, "media session")?;
        if position_ms > 24 * 60 * 60 * 1000 {
            return Err("That position is outside a day of playback.".into());
        }
        self.call(|reply| Cmd::Seek(id, position_ms, reply))?
    }

    fn call<T: Send + 'static>(&self, make: impl FnOnce(Sender<T>) -> Cmd) -> Result<T, String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(make(tx))
            .map_err(|_| "Media service stopped.".to_string())?;
        rx.recv_timeout(Duration::from_secs(6))
            .map_err(|_| "Media controls did not respond in time.".to_string())
    }
}

pub fn probe() -> MediaSnapshot {
    ensure_winrt();
    read_snapshot(None, false)
}

fn validate_command(command: &str) -> Result<(), String> {
    match command {
        "play" | "pause" | "toggle" | "next" | "previous" | "stop" => Ok(()),
        _ => Err("That media command is not supported.".into()),
    }
}

fn ensure_winrt() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
}

fn manager() -> Result<GlobalSystemMediaTransportControlsSessionManager, String> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|err| format!("Windows media controls are unavailable: {err}"))?
        .get()
        .map_err(|err| format!("Windows media controls did not answer: {err}"))
}

fn read_snapshot(selected: Option<&str>, include_art: bool) -> MediaSnapshot {
    let manager = match manager() {
        Ok(value) => value,
        Err(err) => return MediaSnapshot::empty(err),
    };
    let sessions = match list_sessions(&manager) {
        Ok(value) => value,
        Err(err) => return MediaSnapshot::empty(err),
    };
    if sessions.is_empty() {
        return MediaSnapshot {
            sessions: Vec::new(),
            current_id: None,
            detail: "No media session is active. Play something in an app that supports Windows media controls.".into(),
        };
    }
    let mut infos = Vec::new();
    let mut live = Vec::new();
    for (index, session) in sessions.iter().enumerate() {
        if let Ok(info) = describe(session, index, false) {
            live.push(session);
            infos.push(info);
        }
    }
    assign_stable_ids(&mut infos);
    let mut ended = String::new();
    let mut current_id = None;
    if let Some(preferred) = selected {
        let ids: Vec<&str> = infos.iter().map(|info| info.id.as_str()).collect();
        if let Some(index) = crate::pure::find_media_session(&ids, preferred) {
            current_id = Some(infos[index].id.clone());
        } else {
            ended = "The selected session ended. Showing the session Windows considers current.".into();
        }
    }
    if current_id.is_none() {
        if let Ok(current) = manager.GetCurrentSession() {
            if let Ok(info) = describe(&current, 0, false) {
                let key = info.id;
                current_id = infos
                    .iter()
                    .find(|item| item.id == key || item.id.starts_with(&format!("{key}\u{1e}")))
                    .map(|item| item.id.clone());
            }
        }
    }
    if current_id.is_none() {
        current_id = infos.first().map(|info| info.id.clone());
    }
    if include_art {
        if let Some(id) = current_id.clone() {
            if let Some((session, info)) = live.iter().zip(infos.iter_mut()).find(|(_, info)| info.id == id) {
                info.art = artwork(session);
            }
        }
    }
    MediaSnapshot {
        sessions: infos,
        current_id,
        detail: ended,
    }
}

fn assign_stable_ids(infos: &mut [crate::media::MediaSessionInfo]) {
    let keys: Vec<String> = infos.iter().map(|info| info.id.clone()).collect();
    let ids = crate::pure::media_session_ids(&keys);
    for (info, id) in infos.iter_mut().zip(ids) {
        info.id = id;
    }
}

fn list_sessions(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> Result<Vec<GlobalSystemMediaTransportControlsSession>, String> {
    let list = manager
        .GetSessions()
        .map_err(|err| format!("Could not list media sessions: {err}"))?;
    let count = list.Size().map_err(|err| err.to_string())?;
    let mut sessions = Vec::new();
    for index in 0..count {
        if let Ok(session) = list.GetAt(index) {
            sessions.push(session);
        }
    }
    Ok(sessions)
}

fn describe(
    session: &GlobalSystemMediaTransportControlsSession,
    _index: usize,
    include_art: bool,
) -> Result<MediaSessionInfo, String> {
    let props = session
        .TryGetMediaPropertiesAsync()
        .map_err(|err| err.to_string())?
        .get()
        .map_err(|err| err.to_string())?;
    let title = hstring(props.Title());
    let artist = hstring(props.Artist());
    let album = hstring(props.AlbumTitle());
    let app = hstring(session.SourceAppUserModelId());
    let id = crate::pure::media_session_key(&app, &title);
    let info = session.GetPlaybackInfo().map_err(|err| err.to_string())?;
    let status = info
        .PlaybackStatus()
        .map(status_name)
        .unwrap_or("unknown");
    let controls = info.Controls().ok();
    let (position_ms, duration_ms) = timeline(session);
    Ok(MediaSessionInfo {
        id,
        app,
        title,
        artist,
        album,
        status: status.into(),
        position_ms,
        duration_ms,
        can_play: controls.as_ref().and_then(|controls| controls.IsPlayEnabled().ok()).unwrap_or(false),
        can_pause: controls.as_ref().and_then(|controls| controls.IsPauseEnabled().ok()).unwrap_or(false),
        can_next: controls.as_ref().and_then(|controls| controls.IsNextEnabled().ok()).unwrap_or(false),
        can_previous: controls
            .as_ref()
            .and_then(|controls| controls.IsPreviousEnabled().ok())
            .unwrap_or(false),
        can_seek: duration_ms > 0
            && controls
                .as_ref()
                .and_then(|controls| controls.IsPlaybackPositionEnabled().ok())
                .unwrap_or(false),
        art: if include_art { artwork(session) } else { None },
    })
}

fn status_name(status: GlobalSystemMediaTransportControlsSessionPlaybackStatus) -> &'static str {
    if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
        "playing"
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused {
        "paused"
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped {
        "stopped"
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing {
        "changing"
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Opened {
        "opened"
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed {
        "closed"
    } else {
        "unknown"
    }
}

fn timeline(session: &GlobalSystemMediaTransportControlsSession) -> (u64, u64) {
    let Ok(timeline) = session.GetTimelineProperties() else {
        return (0, 0);
    };
    let start = ticks(timeline.StartTime());
    let end = ticks(timeline.EndTime());
    let position = ticks(timeline.Position());
    let duration = end.saturating_sub(start);
    let elapsed = position.saturating_sub(start).min(duration);
    (elapsed, duration)
}

fn ticks(value: windows::core::Result<windows::Foundation::TimeSpan>) -> u64 {
    match value {
        Ok(span) if span.Duration > 0 => (span.Duration / 10_000) as u64,
        _ => 0,
    }
}

fn hstring(value: windows::core::Result<windows::core::HSTRING>) -> String {
    value.map(|text| text.to_string()).unwrap_or_default()
}

fn artwork(session: &GlobalSystemMediaTransportControlsSession) -> Option<String> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let reference = props.Thumbnail().ok()?;
    let stream = reference.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 1_500_000 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size as u32).ok()?.get().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else {
        "image/jpeg"
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}

fn find_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    selected: Option<&str>,
) -> Result<GlobalSystemMediaTransportControlsSession, String> {
    let sessions = list_sessions(manager)?;
    if sessions.is_empty() {
        return Err("No media session is active.".into());
    }
    if let Some(selected) = selected {
        let mut infos = Vec::new();
        let mut live = Vec::new();
        for (index, session) in sessions.iter().enumerate() {
            if let Ok(info) = describe(session, index, false) {
                live.push(session.clone());
                infos.push(info);
            }
        }
        assign_stable_ids(&mut infos);
        let ids: Vec<&str> = infos.iter().map(|info| info.id.as_str()).collect();
        if let Some(pos) = crate::pure::find_media_session(&ids, selected) {
            return Ok(live[pos].clone());
        }
    }
    if let Ok(current) = manager.GetCurrentSession() {
        return Ok(current);
    }
    Ok(sessions.into_iter().next().unwrap())
}

fn transport(selected: Option<&str>, command: &str) -> Result<MediaSnapshot, String> {
    let manager = manager()?;
    let session = find_session(&manager, selected)?;
    let accepted = match command {
        "play" => session.TryPlayAsync(),
        "pause" => session.TryPauseAsync(),
        "toggle" => session.TryTogglePlayPauseAsync(),
        "next" => session.TrySkipNextAsync(),
        "previous" => session.TrySkipPreviousAsync(),
        "stop" => session.TryStopAsync(),
        _ => return Err("That media command is not supported.".into()),
    }
    .map_err(|err| format!("The player rejected the command: {err}"))?
    .get()
    .map_err(|err| format!("The player did not answer: {err}"))?;
    if !accepted {
        return Err("This player did not accept that command.".into());
    }
    Ok(read_snapshot(selected, true))
}

fn seek(id: &str, position_ms: u64) -> Result<(), String> {
    let manager = manager()?;
    let session = find_session(&manager, Some(id))?;
    let start = session
        .GetTimelineProperties()
        .and_then(|timeline| timeline.StartTime())
        .map(|span| span.Duration)
        .unwrap_or(0);
    let ticks = crate::pure::seek_ticks(start, position_ms);
    let accepted = session
        .TryChangePlaybackPositionAsync(ticks)
        .map_err(|err| format!("Seeking is unavailable: {err}"))?
        .get()
        .map_err(|err| format!("The player did not seek: {err}"))?;
    if !accepted {
        return Err("This player does not support seeking.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_probe_does_not_panic() {
        let snapshot = probe();
        assert!(snapshot.sessions.len() < 64);
        for session in &snapshot.sessions {
            assert!(session.position_ms <= session.duration_ms || session.duration_ms == 0);
            assert!(session.art.is_none());
        }
    }
}
