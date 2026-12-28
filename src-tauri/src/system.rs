use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn powershell_literal(value: &str) -> String {
    value.replace("'", "''")
}

pub fn open_target(target: &str) -> Result<(), String> {
    match target {
        "sound" => open_settings("ms-settings:sound"),
        "display" => open_settings("ms-settings:display"),
        "volumeMixer" => open_settings("ms-settings:apps-volume"),
        "taskManager" => Command::new("taskmgr.exe")
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("Could not open Task Manager: {err}")),
        _ => Err("That system shortcut is not available.".into()),
    }
}

fn open_settings(uri: &str) -> Result<(), String> {
    if !uri.starts_with("ms-settings:")
        || uri.chars().any(|ch| ch.is_whitespace() || ch == '"')
    {
        return Err("Refused an unexpected settings link.".into());
    }
    Command::new("cmd.exe")
        .args(["/C", "start", "", uri])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open Windows Settings: {err}"))
}

pub fn lock_workstation() -> Result<(), String> {
    use windows::Win32::System::Shutdown::LockWorkStation;
    unsafe { LockWorkStation() }
        .map_err(|err| format!("Windows refused to lock the workstation: {err}"))
}

pub fn restart_current_process() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    let path = powershell_literal(&exe.display().to_string());
    let script = format!("Start-Sleep -Seconds 2; Start-Process -FilePath '{path}'");
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not schedule a restart: {err}"))
}

#[cfg(test)]
mod tests {
    use super::powershell_literal;

    #[test]
    fn powershell_literal_escapes_single_quotes() {
        assert_eq!(
            powershell_literal(r"C:\Users\O'Neil\GLASSCORE.exe"),
            r"C:\Users\O''Neil\GLASSCORE.exe"
        );
    }

    #[test]
    fn powershell_literal_preserves_ordinary_paths() {
        assert_eq!(
            powershell_literal(r"C:\Program Files\GLASSCORE.exe"),
            r"C:\Program Files\GLASSCORE.exe"
        );
    }
}
