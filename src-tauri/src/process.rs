//! Run a child process with a deadline while draining its output.

use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub struct Captured {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        let text = String::from_utf8_lossy(&bytes);
        let _ = tx.send(text.trim_start_matches('\u{feff}').to_string());
    });
    rx
}

pub fn run_captured(mut command: Command, label: &str, timeout: Duration) -> Result<Captured, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("Could not start {label}: {err}"))?;
    // Read while the child runs; a full pipe would otherwise block it.
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() <= timeout => thread::sleep(Duration::from_millis(25)),
            outcome => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match outcome {
                    Err(err) => err.to_string(),
                    _ => format!("{label} timed out."),
                });
            }
        }
    };
    let grace = Duration::from_secs(2);
    Ok(Captured {
        status,
        stdout: stdout.recv_timeout(grace).unwrap_or_default(),
        stderr: stderr.recv_timeout(grace).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(windows: &str, unix: &str) -> Command {
        let (program, flag, script) = if cfg!(windows) { ("cmd.exe", "/C", windows) } else { ("sh", "-c", unix) };
        let mut command = Command::new(program);
        command.args([flag, script]);
        command
    }

    #[test]
    fn output_larger_than_a_pipe_buffer_is_captured() {
        let command = shell(
            "for /L %i in (1,1,4000) do @echo 0123456789012345678901234567890123456789",
            "i=0; while [ $i -lt 4000 ]; do echo 0123456789012345678901234567890123456789; i=$((i+1)); done",
        );
        let out = run_captured(command, "shell", Duration::from_secs(30)).unwrap();
        assert!(out.status.success());
        assert!(out.stdout.len() >= 160_000);
    }

    #[test]
    fn slow_children_time_out() {
        let command = shell("ping -n 30 127.0.0.1", "exec sleep 30");
        let err = run_captured(command, "shell", Duration::from_millis(200)).err().unwrap();
        assert_eq!(err, "shell timed out.");
    }
}
