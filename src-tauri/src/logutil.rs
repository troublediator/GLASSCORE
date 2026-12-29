use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn log_line(path: &Path, message: &str) {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() > 1_000_000 {
            let rotated = path.with_extension("log.1");
            let _ = std::fs::rename(path, rotated);
        }
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {message}", now_ms());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_logs_rotate() {
        let dir = std::env::temp_dir().join(format!("glasscore-log-{}", std::process::id()));
        let path = dir.join("glasscore.log");
        log_line(&path, "first");
        assert!(std::fs::read_to_string(&path).unwrap().contains("first"));
        std::fs::write(&path, vec![b'x'; 1_000_001]).unwrap();
        log_line(&path, "second");
        assert!(path.with_extension("log.1").exists());
        assert!(std::fs::metadata(&path).unwrap().len() < 100);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
