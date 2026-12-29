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
    let looking = flags.main_visible || flags.island_expanded;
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

pub fn anchor_on_screen(x: i32, y: i32, window_w: i32, screens: &[ScreenRect]) -> bool {
    if window_w <= 0 {
        return false;
    }
    let ax = x.saturating_add(window_w / 2);
    let ay = y.saturating_add(24);
    screens.iter().any(|screen| {
        screen.w > 0
            && screen.h > 0
            && ax >= screen.x
            && ax < screen.x.saturating_add(screen.w)
            && ay >= screen.y
            && ay < screen.y.saturating_add(screen.h)
    })
}

pub fn default_island_position(screen: ScreenRect, window_w: i32, margin: i32) -> (i32, i32) {
    let x = screen.x + (screen.w.saturating_sub(window_w)) / 2;
    let y = screen.y.saturating_add(margin);
    (x, y)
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
        let dx = i64::from(cx - x);
        let dy = i64::from(cy - y);
        dx * dx + dy * dy
    }).expect("areas is not empty")
}

pub fn map_percent_to_range(percent: u32, min: u32, max: u32) -> u32 {
    let percent = percent.min(100);
    if max <= min {
        return min;
    }
    let span = u64::from(max - min);
    min + u32::try_from((span * u64::from(percent)) / 100).unwrap_or(max)
}

pub fn range_to_percent(value: u32, min: u32, max: u32) -> u32 {
    if max <= min {
        return 0;
    }
    let value = value.clamp(min, max);
    u32::try_from((u64::from(value - min) * 100) / u64::from(max - min)).unwrap_or(0)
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn position_must_land_on_a_screen() {
        let screens = [ScreenRect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        }];
        assert!(anchor_on_screen(400, 20, 480, &screens));
        assert!(!anchor_on_screen(4000, 20, 480, &screens));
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
}
