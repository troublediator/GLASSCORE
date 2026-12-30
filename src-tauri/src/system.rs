use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

const WAIT_PID_ARG: &str = "--wait-pid";

pub const REPO_URL: &str = "https://github.com/troublediator/GLASSCORE";

pub fn open_target(target: &str) -> Result<(), String> {
    match target {
        "repo" => Command::new("explorer.exe")
            .arg(REPO_URL)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("Could not open the repository link: {err}")),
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

/// Start a successor that waits for this process to exit before it claims
/// the single-instance mutex. No shell is involved, so any path works.
pub fn restart_current_process() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    Command::new(exe)
        .args(restart_args(std::process::id()))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not schedule a restart: {err}"))
}

fn restart_args(pid: u32) -> [String; 2] {
    [WAIT_PID_ARG.to_string(), pid.to_string()]
}

fn parse_wait_pid(args: &[String]) -> Option<u32> {
    let index = args.iter().position(|arg| arg == WAIT_PID_ARG)?;
    args.get(index + 1)?.parse().ok().filter(|pid| *pid != 0)
}

pub fn wait_for_predecessor() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(pid) = parse_wait_pid(&args) {
        wait_for_exit(pid, 15_000);
    }
}

fn wait_for_exit(pid: u32, timeout_ms: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
            return true;
        };
        let done = WaitForSingleObject(handle, timeout_ms) == WAIT_OBJECT_0;
        let _ = CloseHandle(handle);
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_arguments_round_trip() {
        assert_eq!(parse_wait_pid(&restart_args(4242)), Some(4242));
    }

    #[test]
    fn malformed_restart_arguments_are_ignored() {
        for args in [vec![], vec!["--wait-pid"], vec!["--wait-pid", "x"], vec!["--wait-pid", "0"]] {
            let args: Vec<String> = args.into_iter().map(String::from).collect();
            assert_eq!(parse_wait_pid(&args), None);
        }
    }

    #[test]
    fn successor_waits_until_the_predecessor_exits() {
        let mut child = Command::new("ping.exe")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("child starts");
        assert!(!wait_for_exit(child.id(), 50));
        let _ = child.kill();
        assert!(wait_for_exit(child.id(), 5_000));
        let _ = child.wait();
    }
}
