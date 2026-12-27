use std::path::Path;

use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "GLASSCORE";

fn run_key() -> Result<RegKey, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // The per-user Run key is not guaranteed to exist on fresh Windows profiles
    // or clean CI runners. Creating it is safe and keeps startup toggles deterministic.
    hkcu.create_subkey(RUN_KEY)
        .map(|(key, _)| key)
        .map_err(|err| format!("Could not open or create the startup registry key: {err}"))
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let key = run_key()?;
    if enabled {
        let exe = std::env::current_exe().map_err(|err| err.to_string())?;
        let quoted = quote_path(&exe);
        key.set_value(VALUE_NAME, &quoted)
            .map_err(|err| format!("Could not enable startup: {err}"))?;
    } else if let Err(err) = key.delete_value(VALUE_NAME) {
        if err.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("Could not disable startup: {err}"));
        }
    }
    Ok(())
}

fn quote_path(path: &Path) -> String {
    let text = path.display().to_string().replace('"', "");
    format!("\"{text}\" --autostart")
}

#[cfg(test)]
fn read_value() -> Result<Option<String>, String> {
    let key = run_key()?;
    match key.get_value::<String, _>(VALUE_NAME) {
        Ok(value) => Ok(Some(value)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_quotes_a_path_with_spaces() {
        let quoted = quote_path(Path::new(r"C:\Program Files\GLASSCORE.exe"));
        assert_eq!(quoted, "\"C:\\Program Files\\GLASSCORE.exe\" --autostart");
    }

    #[test]
    fn startup_value_roundtrips_and_is_restored() {
        let previous = read_value().expect("startup key can be read");
        set_enabled(true).expect("startup can be enabled");
        let written = read_value().expect("startup key can be read").expect("value written");
        assert!(written.contains("--autostart"), "{written}");
        set_enabled(false).expect("startup can be disabled");
        assert_eq!(read_value().expect("startup key can be read"), None);
        if let Some(previous) = previous {
            run_key()
                .expect("startup key")
                .set_value(VALUE_NAME, &previous)
                .expect("restore previous startup value");
        }
    }
}

