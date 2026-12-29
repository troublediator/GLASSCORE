use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::pure::{parse_shortcut, SETTINGS_VERSION};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Dark,
    Light,
    Pure,
    Midnight,
    System,
}

impl Default for Theme {
    fn default() -> Self {
        Self::Dark
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    pub opacity: f32,
    pub reduced_motion: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            opacity: 0.72,
            reduced_motion: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct General {
    pub start_with_windows: bool,
    pub start_minimized: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            start_minimized: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IslandSettings {
    pub enabled: bool,
    pub start_expanded: bool,
    pub click_through: bool,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for IslandSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            start_expanded: false,
            click_through: true,
            x: None,
            y: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DesktopSettings {
    pub enabled: bool,
    pub topbar: bool,
    pub dock: bool,
    pub widgets: bool,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            topbar: true,
            dock: true,
            widgets: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioSettings {
    pub show_system_sounds: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            show_system_sounds: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PerformanceSettings {
    pub active_ms: u64,
    pub compact_ms: u64,
    pub show_processes: bool,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            active_ms: 1_000,
            compact_ms: 2_000,
            show_processes: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationSettings {
    pub enabled: bool,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shortcuts {
    pub toggle_island: String,
    pub open_center: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            toggle_island: "Ctrl+Alt+G".into(),
            open_center: "Ctrl+Alt+Shift+C".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub theme: Theme,
    pub appearance: Appearance,
    pub general: General,
    pub island: IslandSettings,
    pub desktop: DesktopSettings,
    pub audio: AudioSettings,
    pub performance: PerformanceSettings,
    pub notifications: NotificationSettings,
    pub shortcuts: Shortcuts,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            theme: Theme::Dark,
            appearance: Appearance::default(),
            general: General::default(),
            island: IslandSettings::default(),
            desktop: DesktopSettings::default(),
            audio: AudioSettings::default(),
            performance: PerformanceSettings::default(),
            notifications: NotificationSettings::default(),
            shortcuts: Shortcuts::default(),
        }
    }
}

pub fn prepare_save(mut settings: Settings) -> Result<Settings, String> {
    normalize_numbers(&mut settings);
    let toggle = parse_shortcut(&settings.shortcuts.toggle_island)?;
    let open = parse_shortcut(&settings.shortcuts.open_center)?;
    if toggle.canonical == open.canonical {
        return Err("The two shortcuts must be different.".into());
    }
    settings.shortcuts.toggle_island = toggle.canonical;
    settings.shortcuts.open_center = open.canonical;
    settings.version = SETTINGS_VERSION;
    if settings.island.x.is_none() || settings.island.y.is_none() {
        settings.island.x = None;
        settings.island.y = None;
    }
    Ok(settings)
}

fn normalize_numbers(settings: &mut Settings) {
    if !settings.appearance.opacity.is_finite() {
        settings.appearance.opacity = Appearance::default().opacity;
    }
    settings.appearance.opacity = settings.appearance.opacity.clamp(0.45, 0.92);
    settings.performance.active_ms = settings.performance.active_ms.clamp(500, 5_000);
    settings.performance.compact_ms = settings.performance.compact_ms.clamp(1_000, 30_000);
    if settings.performance.compact_ms < settings.performance.active_ms {
        settings.performance.compact_ms = settings.performance.active_ms.max(1_000);
    }
}

fn soften_loaded(mut settings: Settings) -> Settings {
    normalize_numbers(&mut settings);
    match parse_shortcut(&settings.shortcuts.toggle_island) {
        Ok(parsed) => settings.shortcuts.toggle_island = parsed.canonical,
        Err(_) => settings.shortcuts.toggle_island = Shortcuts::default().toggle_island,
    }
    match parse_shortcut(&settings.shortcuts.open_center) {
        Ok(parsed) => settings.shortcuts.open_center = parsed.canonical,
        Err(_) => settings.shortcuts.open_center = Shortcuts::default().open_center,
    }
    if settings.shortcuts.toggle_island == settings.shortcuts.open_center {
        settings.shortcuts.open_center = Shortcuts::default().open_center;
        if settings.shortcuts.toggle_island == settings.shortcuts.open_center {
            settings.shortcuts.toggle_island = Shortcuts::default().toggle_island;
        }
    }
    if settings.island.x.is_none() || settings.island.y.is_none() {
        settings.island.x = None;
        settings.island.y = None;
    }
    settings.version = SETTINGS_VERSION;
    settings
}

pub fn decode_settings(text: &str) -> Result<Settings, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let value: Value = serde_json::from_str(text).map_err(|err| err.to_string())?;
    // serde would otherwise accept a JSON array as a struct.
    if !value.is_object() {
        return Err("Settings must be a JSON object.".into());
    }
    let parsed: Settings = serde_json::from_value(value).map_err(|err| err.to_string())?;
    Ok(soften_loaded(parsed))
}

pub fn load_settings(path: &Path) -> Settings {
    if !path.exists() {
        let settings = Settings::default();
        let _ = save_settings(path, &settings);
        return settings;
    }
    match fs::read_to_string(path) {
        Ok(text) => match decode_settings(&text) {
            Ok(settings) => {
                let _ = save_settings(path, &settings);
                settings
            }
            Err(_) => recover_defaults(path),
        },
        Err(_) => recover_defaults(path),
    }
}

fn recover_defaults(path: &Path) -> Settings {
    let backup = corrupt_backup(path);
    let _ = fs::copy(path, backup);
    let settings = Settings::default();
    let _ = save_settings(path, &settings);
    settings
}

fn corrupt_backup(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".corrupt");
    path.with_file_name(name)
}

pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    if path.exists() {
        let backup = path.with_extension("bak");
        let _ = fs::copy(path, backup);
    }
    let text = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    write_atomic(path, &(text + "\n"))
}

/// Replace a file through a sibling temp file so a crash cannot truncate it.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    static WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = WRITER.lock().unwrap_or_else(|err| err.into_inner());
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let temp = path.with_file_name(name);
    let result = fs::write(&temp, text).and_then(|()| fs::rename(&temp, path));
    if let Err(err) = result {
        let _ = fs::remove_file(&temp);
        return Err(err.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_prefixed_json_still_loads() {
        let settings = decode_settings("\u{feff}{\"theme\":\"light\"}").unwrap();
        assert_eq!(settings.theme, Theme::Light);
    }

    #[test]
    fn desktop_overlay_is_off_by_default_and_legacy_settings_migrate() {
        let settings = decode_settings(r#"{"theme":"dark"}"#).unwrap();
        assert!(!settings.desktop.enabled);
        assert!(settings.desktop.topbar);
        assert!(settings.desktop.dock);
        assert!(settings.desktop.widgets);
    }

    #[test]
    fn partial_json_fills_defaults_and_current_version() {
        let settings = decode_settings(r#"{"theme":"midnight"}"#).unwrap();
        assert_eq!(settings.version, SETTINGS_VERSION);
        assert_eq!(settings.theme, Theme::Midnight);
        assert_eq!(settings.shortcuts.toggle_island, "Ctrl+Alt+G");
        assert!((settings.appearance.opacity - 0.72).abs() < 0.001);
    }

    #[test]
    fn save_rejects_duplicate_shortcuts_and_canonicalizes() {
        let mut settings = Settings::default();
        settings.shortcuts.toggle_island = "ctrl+alt+g".into();
        let saved = prepare_save(settings.clone()).unwrap();
        assert_eq!(saved.shortcuts.toggle_island, "Ctrl+Alt+G");

        settings.shortcuts.open_center = "Ctrl+Alt+G".into();
        assert!(prepare_save(settings).is_err());
    }

    #[test]
    fn corrupt_file_is_kept_and_defaults_are_loaded() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "glasscore-settings-{}-{stamp}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        fs::write(&path, "{not json").unwrap();
        let settings = load_settings(&path);
        assert_eq!(settings.theme, Theme::Dark);
        assert!(corrupt_backup(&path).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_object_json_is_rejected() {
        for text in ["[]", "null", "42", "\"dark\""] {
            assert!(decode_settings(text).is_err(), "{text}");
        }
    }

    #[test]
    fn saving_replaces_the_file_and_keeps_a_backup() {
        let dir = std::env::temp_dir().join(format!("glasscore-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");
        let mut settings = load_settings(&path);
        settings.theme = Theme::Pure;
        save_settings(&path, &settings).unwrap();
        assert_eq!(load_settings(&path).theme, Theme::Pure);
        assert!(path.with_extension("bak").exists());
        assert!(!dir.join("settings.json.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn loaded_numbers_are_clamped() {
        let settings = decode_settings(
            r#"{"appearance":{"opacity":5},"performance":{"activeMs":1,"compactMs":999999}}"#,
        )
        .unwrap();
        assert!((settings.appearance.opacity - 0.92).abs() < 0.001);
        assert_eq!(settings.performance.active_ms, 500);
        assert_eq!(settings.performance.compact_ms, 30_000);
    }
}
