use std::path::Path;

use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "GLASSCORE";

fn run_key() -> Result<RegKey, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_SET_VALUE)
        .map_err(|err| format!("Could not open the startup registry key: {err}"))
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

