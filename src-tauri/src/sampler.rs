use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::audio::VolumeEvent;
use crate::perf::PerfState;
use crate::pure::{cadence, ViewFlags};
use crate::state::AppState;
use crate::util::lock;

pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("glasscore-sampler".into())
        .spawn(move || {
            let mut perf = PerfState::new();
            let mut last_perf = Instant::now() - Duration::from_secs(30);
            let mut last_media = last_perf;
            let mut last_volume = last_perf;
            let mut last_flags = ViewFlags::default();
            let mut last_volume_value: Option<(Option<f32>, Option<bool>)> = None;
            let mut layout = crate::pure::ChangeWatch::new(crate::desktop_overlay::layout_key(&app));
            loop {
                if layout.changed(crate::desktop_overlay::layout_key(&app)) {
                    crate::desktop_overlay::relayout(&app);
                }
                let state = app.state::<AppState>();
                let mut flags = *lock(&state.flags);
                flags.main_visible = visible(&app, "main");
                flags.island_visible = visible(&app, "island");
                flags.overlay_visible = visible(&app, "topbar") || visible(&app, "dock");
                {
                    let mut shared = lock(&state.flags);
                    shared.main_visible = flags.main_visible;
                    shared.island_visible = flags.island_visible;
                    shared.overlay_visible = flags.overlay_visible;
                }
                if flags != last_flags {
                    let _ = app.emit("shell-visibility", flags);
                    last_flags = flags;
                }
                let settings = lock(&state.settings).clone();
                let pace = cadence(flags, settings.performance.active_ms, settings.performance.compact_ms);
                let now = Instant::now();
                if let Some(interval) = pace.volume_ms {
                    if now.duration_since(last_volume) >= Duration::from_millis(interval) {
                        last_volume = now;
                        if let Ok((volume, muted)) = state.audio.master() {
                            if volume_changed(last_volume_value, (volume, muted)) {
                                last_volume_value = Some((volume, muted));
                                let _ = app.emit("volume", VolumeEvent { volume, muted });
                            }
                        }
                    }
                }
                if let Some(interval) = pace.media_ms {
                    if now.duration_since(last_media) >= Duration::from_millis(interval) {
                        last_media = now;
                        let selected = lock(&state.selected_session).clone();
                        if let Ok(snapshot) = state.media.snapshot(selected.clone(), false) {
                            state.forget_ended_session(selected.as_deref(), &snapshot);
                            if let Some(tray) = app.tray_by_id("tray") {
                                let title = snapshot
                                    .current_id
                                    .as_ref()
                                    .and_then(|id| snapshot.sessions.iter().find(|session| &session.id == id))
                                    .map(|session| session.title.clone())
                                    .filter(|title| !title.is_empty());
                                let _ = tray.set_tooltip(Some(title.unwrap_or_else(|| "GLASSCORE".into())));
                            }
                            let _ = app.emit("media", snapshot);
                        }
                    }
                }
                if let Some(interval) = pace.perf_ms {
                    if now.duration_since(last_perf) >= Duration::from_millis(interval) {
                        last_perf = now;
                        let processes = pace.processes && settings.performance.show_processes;
                        let sample = perf.sample(processes, pace.temps);
                        let _ = app.emit("metrics", sample);
                    }
                }
                let sleep_ms = [pace.perf_ms, pace.media_ms, pace.volume_ms]
                    .into_iter()
                    .flatten()
                    .min()
                    .unwrap_or(400)
                    .min(1000);
                thread::sleep(Duration::from_millis(sleep_ms));
            }
        })
        .ok();
}

fn visible(app: &AppHandle, label: &str) -> bool {
    app.get_webview_window(label)
        .and_then(|window| {
            let shown = window.is_visible().unwrap_or(false);
            let minimized = window.is_minimized().unwrap_or(false);
            Some(shown && !minimized)
        })
        .unwrap_or(false)
}

fn volume_changed(
    previous: Option<(Option<f32>, Option<bool>)>,
    next: (Option<f32>, Option<bool>),
) -> bool {
    match previous {
        None => true,
        Some((volume, muted)) => {
            muted != next.1
                || match (volume, next.0) {
                    (None, None) => false,
                    (Some(left), Some(right)) => (left - right).abs() > 0.005,
                    _ => true,
                }
        }
    }
}
