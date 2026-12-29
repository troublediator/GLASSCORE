use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

pub fn powershell(script: &str, timeout: Duration) -> Result<String, String> {
    // Localized Windows writes OEM code pages by default, which is not UTF-8.
    let script = format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; {script}");
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW);
    let captured = crate::process::run_captured(command, "PowerShell", timeout)?;
    if captured.status.success() {
        return Ok(captured.stdout);
    }
    let message = captured.stderr.trim();
    if message.is_empty() {
        return Err(format!("PowerShell exited with {}", captured.status.code().unwrap_or(-1)));
    }
    Err(message.to_string())
}

pub fn with_timeout<T: Send + 'static>(
    timeout: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    thread::Builder::new()
        .name("glasscore-timeout".into())
        .spawn(move || {
            let _ = tx.send(work());
        })
        .map_err(|err| err.to_string())?;
    rx.recv_timeout(timeout)
        .map_err(|_| "The request timed out.".to_string())
}

pub fn utf16_buf(buf: &[u16]) -> String {
    let end = buf.iter().position(|unit| *unit == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powershell_keeps_non_ascii_output_and_errors() {
        let text = "[string][char]0x416 + [char]0x44F";
        let out = powershell(text, Duration::from_secs(20)).expect("output");
        assert_eq!(out.trim(), "Жя");
        let err = powershell(&format!("throw ({text})"), Duration::from_secs(20)).expect_err("error");
        assert!(err.contains("Жя"), "{err}");
    }
}
