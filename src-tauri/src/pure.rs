//! Deterministic helpers with no Windows calls.

use serde::{Deserialize, Serialize};

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewFlags {
    pub main_visible: bool,
    pub island_visible: bool,
    pub island_expanded: bool,
    pub performance_open: bool,
    #[serde(default)]
    pub overlay_visible: bool,
}

impl Default for ViewFlags {
    fn default() -> Self {
        Self {
            main_visible: false,
            island_visible: false,
            island_expanded: false,
            performance_open: false,
            overlay_visible: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cadence {
    pub perf_ms: Option<u64>,
    pub media_ms: Option<u64>,
    pub volume_ms: Option<u64>,
    pub processes: bool,
    pub temps: bool,
}

pub fn cadence(flags: ViewFlags, active_ms: u64, compact_ms: u64) -> Cadence {
    let active = active_ms.clamp(500, 5_000);
    let mut compact = compact_ms.clamp(1_000, 30_000);
    if compact < active {
        compact = active;
    }
    if !flags.main_visible && !flags.island_visible && !flags.overlay_visible {
        return Cadence {
            perf_ms: None,
            media_ms: None,
            volume_ms: None,
            processes: false,
            temps: false,
        };
    }
    let detailed = flags.main_visible && flags.performance_open;
    let looking = flags.main_visible || (flags.island_visible && flags.island_expanded);
    Cadence {
        perf_ms: Some(if detailed { active } else { compact }),
        media_ms: Some(if looking { active.min(1_000) } else { compact }),
        volume_ms: Some(if looking { 500 } else { compact }),
        processes: detailed,
        temps: detailed,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedShortcut {
    pub canonical: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
    pub key: String,
}

pub fn parse_shortcut(input: &str) -> Result<ParsedShortcut, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("A shortcut is required.".into());
    }
    if trimmed.len() > 48 {
        return Err("That shortcut is too long.".into());
    }
    let parts: Vec<&str> = trimmed
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 2 {
        return Err("Use at least one modifier and a key, such as Ctrl+Alt+G.".into());
    }

    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut super_key = false;
    let mut key: Option<String> = None;

    for (index, part) in parts.iter().enumerate() {
        let is_last = index + 1 == parts.len();
        let lower = part.to_ascii_lowercase();
        let modifier = match lower.as_str() {
            "ctrl" | "control" => Some("ctrl"),
            "alt" | "opt" | "option" => Some("alt"),
            "shift" => Some("shift"),
            "super" | "win" | "meta" | "windows" => Some("super"),
            _ => None,
        };
        if let Some(name) = modifier {
            if is_last {
                return Err(
                    "The shortcut must end with a letter, number, or function key.".into(),
                );
            }
            match name {
                "ctrl" if ctrl => return Err("Ctrl is repeated.".into()),
                "alt" if alt => return Err("Alt is repeated.".into()),
                "shift" if shift => return Err("Shift is repeated.".into()),
                "super" if super_key => return Err("Super is repeated.".into()),
                "ctrl" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "super" => super_key = true,
                _ => {}
            }
            continue;
        }
        if !is_last {
            return Err(format!(
                "\"{part}\" is not a modifier. Put modifiers before the key."
            ));
        }
        key = Some(canonical_key(part)?);
    }

    let key = key.ok_or_else(|| {
        "The shortcut must end with a letter, number, or function key.".to_string()
    })?;
    if !(ctrl || alt || shift || super_key) {
        return Err("Add a modifier so the shortcut does not swallow a normal key.".into());
    }

    let mut bits = Vec::new();
    if ctrl {
        bits.push("Ctrl");
    }
    if alt {
        bits.push("Alt");
    }
    if shift {
        bits.push("Shift");
    }
    if super_key {
        bits.push("Super");
    }
    bits.push(key.as_str());
    Ok(ParsedShortcut {
        canonical: bits.join("+"),
        ctrl,
        alt,
        shift,
        super_key,
        key,
    })
}

fn canonical_key(part: &str) -> Result<String, String> {
    let lower = part.to_ascii_lowercase();
    if lower.len() == 1 {
        let ch = lower.chars().next().unwrap();
        if ch.is_ascii_alphabetic() {
            return Ok(ch.to_ascii_uppercase().to_string());
        }
        if ch.is_ascii_digit() {
            return Ok(ch.to_string());
        }
    }
    if let Some(rest) = lower.strip_prefix('f') {
        if let Ok(number) = rest.parse::<u8>() {
            if (1..=12).contains(&number) {
                return Ok(format!("F{number}"));
            }
        }
    }
    Err(format!(
        "\"{part}\" is not a supported key. Use A–Z, 0–9, or F1–F12."
    ))
}

/// Virtual-key code for a canonical key. Letters and digits use their ASCII code.
pub fn virtual_key(key: &str) -> Option<u16> {
    if key.len() == 1 {
        let ch = key.chars().next()?;
        if ch.is_ascii_alphanumeric() {
            return Some(ch as u16);
        }
    }
    let rest = key.strip_prefix('F')?;
    let number: u16 = rest.parse().ok()?;
    if (1..=12).contains(&number) {
        Some(0x70 + number - 1)
    } else {
        None
    }
}

pub fn modifier_mask(shortcut: &ParsedShortcut) -> u32 {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;
    let mut mask = MOD_NOREPEAT;
    if shortcut.alt {
        mask |= MOD_ALT;
    }
    if shortcut.ctrl {
        mask |= MOD_CONTROL;
    }
    if shortcut.shift {
        mask |= MOD_SHIFT;
    }
    if shortcut.super_key {
        mask |= MOD_WIN;
    }
    mask
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn default_island_position(screen: ScreenRect, window_w: i32, margin: i32) -> (i32, i32) {
    let x = screen.x + (screen.w.saturating_sub(window_w)) / 2;
    let y = screen.y.saturating_add(margin);
    (x, y)
}

/// Shrink and center a window that does not fit its work area. Returns `None`
/// when the window already fits, so normal placement is left alone.
pub fn fit_in_work_area(window: ScreenRect, area: ScreenRect) -> Option<ScreenRect> {
    if area.w <= 0 || area.h <= 0 {
        return None;
    }
    let fits = window.x >= area.x
        && window.y >= area.y
        && window.x.saturating_add(window.w) <= area.x.saturating_add(area.w)
        && window.y.saturating_add(window.h) <= area.y.saturating_add(area.h);
    if fits {
        return None;
    }
    let w = window.w.min(area.w);
    let h = window.h.min(area.h);
    Some(ScreenRect {
        x: area.x.saturating_add((area.w - w) / 2),
        y: area.y.saturating_add((area.h - h) / 2),
        w,
        h,
    })
}

/// Gap above the island. The island card sits `inset` below its window edge,
/// so the card lands `margin` below the top bar when that bar is shown.
pub fn island_top_margin(margin: i32, topbar: i32, inset: i32) -> i32 {
    if topbar <= 0 {
        margin
    } else {
        topbar.saturating_add(margin).saturating_sub(inset).max(margin)
    }
}

/// Keep an island attached to its default spot. A move while that spot is
/// unchanged is a user drag; a move after the spot itself shifted comes from
/// a display change and keeps the attachment.
pub fn track_home(tracked: Option<(i32, i32)>, moved_to: (i32, i32), home: (i32, i32)) -> Option<(i32, i32)> {
    match tracked {
        Some(previous) if previous != home || moved_to == home => Some(home),
        _ => None,
    }
}

/// Reports when an observed value changes. Missing readings are ignored.
pub struct ChangeWatch<T> {
    last: Option<T>,
}

impl<T: PartialEq> ChangeWatch<T> {
    pub fn new(last: Option<T>) -> Self {
        Self { last }
    }

    pub fn changed(&mut self, next: Option<T>) -> bool {
        let Some(next) = next else {
            return false;
        };
        if self.last.as_ref() == Some(&next) {
            return false;
        }
        self.last = Some(next);
        true
    }
}

/// Whether a point lies inside any of the given rectangles, grown by `pad`.
pub fn hits_any(rects: &[(f64, f64, f64, f64)], x: f64, y: f64, pad: f64) -> bool {
    rects
        .iter()
        .any(|&(left, top, w, h)| x >= left - pad && x <= left + w + pad && y >= top - pad && y <= top + h + pad)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Hide,
    Quit,
}

/// Closing the control center without a tray icon quits: the hidden helper
/// windows would otherwise keep an unreachable process alive. Hiding the
/// island never quits, because the control center is still there.
pub fn close_action(label: &str, tray_ready: bool) -> CloseAction {
    if tray_ready || label != "main" {
        CloseAction::Hide
    } else {
        CloseAction::Quit
    }
}

/// Keep the island inside a work area. Physical pixels, so DPI is already in the rects.
pub fn clamp_island_origin(
    x: i32,
    y: i32,
    window_w: i32,
    window_h: i32,
    areas: &[ScreenRect],
) -> (i32, i32) {
    if areas.is_empty() || window_w <= 0 || window_h <= 0 {
        return (x, y);
    }
    let anchor_x = x.saturating_add(window_w / 2);
    let anchor_y = y.saturating_add(24);
    let area = areas
        .iter()
        .find(|area| contains(area, anchor_x, anchor_y))
        .unwrap_or_else(|| nearest(areas, anchor_x, anchor_y));
    let min_x = area.x;
    let max_x = area.x.saturating_add(area.w).saturating_sub(window_w);
    let min_y = area.y;
    let max_y = area
        .y
        .saturating_add(area.h)
        .saturating_sub(window_h.min(120))
        .max(min_y);
    let next_x = if max_x < min_x {
        area.x
    } else {
        x.clamp(min_x, max_x)
    };
    let next_y = y.clamp(min_y, max_y);
    (next_x, next_y)
}

fn contains(area: &ScreenRect, x: i32, y: i32) -> bool {
    area.w > 0
        && area.h > 0
        && x >= area.x
        && x < area.x.saturating_add(area.w)
        && y >= area.y
        && y < area.y.saturating_add(area.h)
}

fn nearest(areas: &[ScreenRect], x: i32, y: i32) -> &ScreenRect {
    areas.iter().min_by_key(|area| {
        let cx = area.x.saturating_add(area.w / 2);
        let cy = area.y.saturating_add(area.h / 2);
        let dx = i64::from(cx) - i64::from(x);
        let dy = i64::from(cy) - i64::from(y);
        i128::from(dx * dx) + i128::from(dy * dy)
    }).expect("areas is not empty")
}

pub fn map_percent_to_range(percent: u32, min: u32, max: u32) -> u32 {
    let percent = percent.min(100);
    if max <= min {
        return min;
    }
    let span = u64::from(max - min);
    min + u32::try_from((span * u64::from(percent) + 50) / 100).unwrap_or(max)
}

pub fn range_to_percent(value: u32, min: u32, max: u32) -> u32 {
    if max <= min {
        return 0;
    }
    let value = value.clamp(min, max);
    let span = u64::from(max - min);
    u32::try_from((u64::from(value - min) * 100 + span / 2) / span).unwrap_or(0)
}

pub fn is_3d_engine(instance: &str) -> bool {
    instance.to_ascii_lowercase().contains("engtype_3d")
}

pub fn finite_unit(value: f32) -> Result<f32, String> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err("Volume must be a number from 0 to 1.".into());
    }
    Ok(value)
}

/// Stable media ids. Duplicate app+title pairs get an index suffix.
pub fn media_session_ids(keys: &[String]) -> Vec<String> {
    let mut counts = std::collections::HashMap::<&str, usize>::new();
    for key in keys {
        *counts.entry(key.as_str()).or_insert(0) += 1;
    }
    let mut seen = std::collections::HashMap::<&str, usize>::new();
    keys.iter()
        .map(|key| {
            if counts.get(key.as_str()).copied().unwrap_or(0) <= 1 {
                key.clone()
            } else {
                let next = seen.entry(key.as_str()).or_insert(0);
                let id = format!("{key}\u{1e}{next}");
                *next += 1;
                id
            }
        })
        .collect()
}

pub fn bounded_id(id: &str, label: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 1024 || id.contains('\0') {
        return Err(format!("That {label} is not valid."));
    }
    Ok(())
}

/// Utilization of the busiest 3D engine. Windows reports one counter per
/// process, so the processes sharing an engine are summed first.
pub fn gpu_engine_peak(rows: &[(String, f64)]) -> Option<f32> {
    let mut engines = std::collections::HashMap::<String, f64>::new();
    for (name, value) in rows {
        if !is_3d_engine(name) || !value.is_finite() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let engine = lower.find("luid_").map_or(lower.as_str(), |at| &lower[at..]);
        *engines.entry(engine.to_string()).or_insert(0.0) += value.max(0.0);
    }
    engines
        .into_values()
        .reduce(f64::max)
        .map(|value| value.clamp(0.0, 100.0) as f32)
}

/// Find the selected session. Ids are `app<US>title`, so after a track change
/// the same player is matched by app when that player has a single session.
pub fn find_media_session(ids: &[&str], wanted: &str) -> Option<usize> {
    if let Some(index) = ids.iter().position(|id| *id == wanted) {
        return Some(index);
    }
    let (app, _) = wanted.split_once('\u{1f}')?;
    if app.is_empty() {
        return None;
    }
    let mut same_app = ids
        .iter()
        .enumerate()
        .filter(|(_, id)| id.split_once('\u{1f}').is_some_and(|(other, _)| other == app));
    let (index, _) = same_app.next()?;
    same_app.next().is_none().then_some(index)
}

/// Keep generated media ids inside the limit `bounded_id` enforces.
pub fn media_session_key(app: &str, title: &str) -> String {
    let mut key = format!("{}\u{1f}{}", app.replace('\0', ""), title.replace('\0', ""));
    let mut end = key.len().min(1000);
    while !key.is_char_boundary(end) {
        end -= 1;
    }
    key.truncate(end);
    key
}

/// Convert a position relative to the start of a timeline into absolute ticks.
pub fn seek_ticks(start_ticks: i64, position_ms: u64) -> i64 {
    let offset = i64::try_from(position_ms)
        .unwrap_or(i64::MAX)
        .saturating_mul(10_000);
    start_ticks.max(0).saturating_add(offset)
}

/// Whether saving settings should change island visibility. Unrelated saves
/// leave an island the user hid where it is.
pub fn island_visibility_change(before: bool, after: bool) -> Option<bool> {
    (before != after).then_some(after)
}

/// Without a tray icon a hidden start would leave no way back in.
pub fn show_main_at_start(autostart: bool, start_minimized: bool, tray_ready: bool) -> bool {
    !tray_ready || (!autostart && !start_minimized)
}

/// Malformed volume CLI arguments must fail instead of launching the app.
#[derive(Debug, PartialEq)]
pub enum VolumeCli {
    Get(String),
    Set(f32, String),
}

pub fn parse_volume_cli(args: &[String]) -> Result<Option<VolumeCli>, String> {
    for (index, arg) in args.iter().enumerate() {
        match arg.as_str() {
            "--get-volume" => {
                let path = args.get(index + 1).ok_or("--get-volume needs an output path.")?;
                return Ok(Some(VolumeCli::Get(path.clone())));
            }
            "--set-volume" => {
                let usage = "--set-volume needs a level and an output path.";
                let level = args.get(index + 1).ok_or(usage)?;
                let level = level.parse::<f32>().map_err(|_| usage.to_string())?;
                let path = args.get(index + 2).ok_or(usage)?;
                return Ok(Some(VolumeCli::Set(level, path.clone())));
            }
            _ => {}
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> ScreenRect {
        ScreenRect { x, y, w, h }
    }

    #[test]
    fn oversized_window_is_fitted_into_the_work_area() {
        assert_eq!(
            fit_in_work_area(rect(123, 0, 1120, 760), rect(0, 0, 1366, 728)),
            Some(rect(123, 0, 1120, 728))
        );
        assert_eq!(
            fit_in_work_area(rect(0, 8, 1044, 760), rect(0, 0, 1024, 728)),
            Some(rect(0, 0, 1024, 728))
        );
        assert_eq!(
            fit_in_work_area(rect(-1300, 0, 1120, 760), rect(-1280, 40, 1280, 680)),
            Some(rect(-1200, 40, 1120, 680))
        );
        assert_eq!(fit_in_work_area(rect(400, 140, 1120, 760), rect(0, 0, 1920, 1040)), None);
        assert_eq!(fit_in_work_area(rect(0, 0, 100, 100), rect(0, 0, 0, 0)), None);
    }

    #[test]
    fn island_starts_below_the_top_bar() {
        assert_eq!(island_top_margin(16, 0, 10), 16);
        assert_eq!(island_top_margin(16, 44, 10) + 10, 60);
    }

    #[test]
    fn island_stays_home_across_display_changes_until_dragged() {
        let home = (720, 50);
        assert_eq!(track_home(Some(home), home, home), Some(home));
        assert_eq!(track_home(Some(home), (800, 90), home), None);
        assert_eq!(track_home(Some(home), (401, 52), (400, 50)), Some((400, 50)));
        assert_eq!(track_home(None, home, home), None);
    }

    #[test]
    fn display_changes_are_reported_once() {
        let mut watch = ChangeWatch::new(Some(1920));
        assert!(!watch.changed(Some(1920)));
        assert!(!watch.changed(None));
        assert!(!watch.changed(Some(1920)));
        assert!(watch.changed(Some(1280)));
        assert!(!watch.changed(Some(1280)));
    }

    #[test]
    fn only_drawn_regions_take_clicks() {
        let regions = [(10.0, 0.0, 740.0, 60.0), (130.0, 80.0, 500.0, 76.0)];
        assert!(hits_any(&regions, 300.0, 100.0, 0.0));
        assert!(hits_any(&regions, 20.0, 20.0, 0.0));
        assert!(!hits_any(&regions, 20.0, 100.0, 0.0));
        assert!(hits_any(&regions, 125.0, 100.0, 8.0));
        assert!(!hits_any(&[], 0.0, 0.0, 8.0));
    }

    #[test]
    fn closing_without_a_tray_quits_only_from_the_control_center() {
        assert_eq!(close_action("main", true), CloseAction::Hide);
        assert_eq!(close_action("main", false), CloseAction::Quit);
        assert_eq!(close_action("island", false), CloseAction::Hide);
        assert_eq!(close_action("island", true), CloseAction::Hide);
    }

    #[test]
    fn hidden_windows_do_not_sample() {
        let flags = ViewFlags::default();
        let cadence = cadence(flags, 1000, 2000);
        assert_eq!(cadence.perf_ms, None);
        assert_eq!(cadence.media_ms, None);
        assert_eq!(cadence.volume_ms, None);
        assert!(!cadence.processes);
        assert!(!cadence.temps);
    }

    #[test]
    fn overlay_alone_keeps_sampling() {
        let flags = ViewFlags {
            overlay_visible: true,
            ..ViewFlags::default()
        };
        let cadence = cadence(flags, 1000, 2000);
        assert_eq!(cadence.perf_ms, Some(2000));
        assert_eq!(cadence.media_ms, Some(2000));
        assert_eq!(cadence.volume_ms, Some(2000));
    }

    #[test]
    fn compact_island_samples_slowly_without_process_list() {
        let flags = ViewFlags {
            island_visible: true,
            ..ViewFlags::default()
        };
        let cadence = cadence(flags, 1000, 2000);
        assert_eq!(cadence.perf_ms, Some(2000));
        assert_eq!(cadence.media_ms, Some(2000));
        assert_eq!(cadence.volume_ms, Some(2000));
        assert!(!cadence.processes);
        assert!(!cadence.temps);
    }

    #[test]
    fn performance_page_samples_faster_and_includes_processes() {
        let flags = ViewFlags {
            main_visible: true,
            performance_open: true,
            ..ViewFlags::default()
        };
        let cadence = cadence(flags, 1000, 2000);
        assert_eq!(cadence.perf_ms, Some(1000));
        assert_eq!(cadence.volume_ms, Some(500));
        assert!(cadence.processes);
        assert!(cadence.temps);
    }

    #[test]
    fn shortcuts_are_canonical_and_reject_bare_keys() {
        let parsed = parse_shortcut(" ctrl+alt+g ").unwrap();
        assert_eq!(parsed.canonical, "Ctrl+Alt+G");
        assert!(parsed.ctrl && parsed.alt && !parsed.shift);
        assert_eq!(virtual_key(&parsed.key), Some(b'G' as u16));
        assert!(parse_shortcut("G").is_err());
        assert!(parse_shortcut("Ctrl+Alt").is_err());
        assert!(parse_shortcut("Ctrl+Ctrl+G").is_err());
        assert_eq!(parse_shortcut("super+f5").unwrap().canonical, "Super+F5");
        assert_eq!(virtual_key("F5"), Some(0x74));
    }

    #[test]
    fn default_position_is_centered() {
        let screens = [ScreenRect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        }];
        assert_eq!(
            default_island_position(screens[0], 480, 16),
            ((1920 - 480) / 2, 16)
        );
    }

    #[test]
    fn duplicate_media_sessions_keep_distinct_ids() {
        let keys = vec![
            "Spotify\u{1f}Song".into(),
            "Spotify\u{1f}Song".into(),
            "Chrome\u{1f}Video".into(),
        ];
        let ids = media_session_ids(&keys);
        assert_eq!(ids.len(), 3);
        assert_ne!(ids[0], ids[1]);
        assert_eq!(ids[2], "Chrome\u{1f}Video");
        assert!(ids[0].starts_with("Spotify\u{1f}Song"));
    }

    #[test]
    fn island_is_clamped_into_the_work_area() {
        let areas = [
            ScreenRect { x: 0, y: 0, w: 1920, h: 1040 },
            ScreenRect { x: 1920, y: 0, w: 1280, h: 800 },
        ];
        assert_eq!(clamp_island_origin(400, 20, 480, 380, &areas), (400, 20));
        let (x, y) = clamp_island_origin(-2000, -400, 480, 380, &areas);
        assert!(x >= 0 && y >= 0);
        let (x, y) = clamp_island_origin(5000, 20, 480, 380, &areas);
        assert!(x >= 1920);
        assert!(x + 480 <= 1920 + 1280);
        assert_eq!(y, 20);
    }

    #[test]
    fn brightness_mapping_uses_the_reported_range() {
        assert_eq!(map_percent_to_range(50, 0, 100), 50);
        assert_eq!(map_percent_to_range(0, 10, 50), 10);
        assert_eq!(map_percent_to_range(100, 10, 50), 50);
        assert_eq!(range_to_percent(30, 10, 50), 50);
        assert_eq!(map_percent_to_range(40, 5, 5), 5);
    }

    #[test]
    fn gpu_parser_keeps_3d_engines_only() {
        assert!(is_3d_engine(
            "pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D"
        ));
        assert!(!is_3d_engine(
            "pid_1_luid_0x0_0x1_phys_0_eng_1_engtype_Copy"
        ));
    }

    #[test]
    fn extreme_saved_positions_do_not_overflow() {
        let areas = [ScreenRect { x: -1920, y: -100, w: 1920, h: 1040 }];
        let (x, y) = clamp_island_origin(i32::MAX, i32::MAX, 480, 380, &areas);
        assert!((-1920..=-480).contains(&x));
        assert!((-100..=940).contains(&y));
    }

    #[test]
    fn brightness_round_trips_on_common_ranges() {
        for max in [100, 255] {
            for percent in 0..=100 {
                let raw = map_percent_to_range(percent, 0, max);
                assert_eq!(range_to_percent(raw, 0, max), percent);
            }
        }
    }

    #[test]
    fn hidden_expanded_island_does_not_speed_up_sampling() {
        let flags = ViewFlags { overlay_visible: true, island_expanded: true, ..ViewFlags::default() };
        assert_eq!(cadence(flags, 1000, 2000).volume_ms, Some(2000));
    }

    #[test]
    fn gpu_peak_sums_processes_on_one_engine() {
        let rows = vec![
            ("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 30.0),
            ("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 25.0),
            ("pid_1_luid_0x0_0x2_phys_0_eng_0_engtype_3D".to_string(), 40.0),
            ("pid_1_luid_0x0_0x1_phys_0_eng_1_engtype_Copy".to_string(), 90.0),
        ];
        assert_eq!(gpu_engine_peak(&rows), Some(55.0));
        assert_eq!(gpu_engine_peak(&[]), None);
    }

    #[test]
    fn media_selection_follows_the_player_across_tracks() {
        let ids = ["chrome\u{1f}video", "spotify\u{1f}next"];
        assert_eq!(find_media_session(&ids, "spotify\u{1f}old"), Some(1));
        assert_eq!(find_media_session(&ids, "vlc\u{1f}old"), None);
        let twins = ["chrome\u{1f}a", "chrome\u{1f}b"];
        assert_eq!(find_media_session(&twins, "chrome\u{1f}b"), Some(1));
        assert_eq!(find_media_session(&twins, "chrome\u{1f}c"), None);
    }

    #[test]
    fn long_media_titles_produce_valid_ids() {
        let key = media_session_key("app", &"я".repeat(2000));
        let ids = media_session_ids(&[key.clone(), key]);
        assert!(ids.iter().all(|id| bounded_id(id, "media session").is_ok()));
    }

    #[test]
    fn seeking_is_relative_to_the_timeline_start() {
        assert_eq!(seek_ticks(0, 1000), 10_000_000);
        assert_eq!(seek_ticks(50_000_000, 1000), 60_000_000);
    }

    #[test]
    fn window_visibility_rules() {
        assert_eq!(island_visibility_change(true, true), None);
        assert_eq!(island_visibility_change(false, true), Some(true));
        assert!(!show_main_at_start(true, false, true));
        assert!(!show_main_at_start(false, true, true));
        assert!(show_main_at_start(true, true, false));
    }

    #[test]
    fn malformed_volume_arguments_are_errors() {
        let parse = |args: &[&str]| parse_volume_cli(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(parse(&["--autostart"]), Ok(None));
        assert_eq!(parse(&["--get-volume", "o.json"]), Ok(Some(VolumeCli::Get("o.json".into()))));
        assert_eq!(parse(&["--set-volume", "0.5", "o.json"]), Ok(Some(VolumeCli::Set(0.5, "o.json".into()))));
        assert!(parse(&["--get-volume"]).is_err());
        assert!(parse(&["--set-volume", "loud", "o.json"]).is_err());
        assert!(parse(&["--set-volume", "0.5"]).is_err());
    }
}
