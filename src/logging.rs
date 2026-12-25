use chrono::Utc;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static LOG_FILE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

fn log_slot() -> &'static Mutex<Option<PathBuf>> {
    LOG_FILE.get_or_init(|| Mutex::new(None))
}

/// 初始化文件日志路径（仅写入 `data_dir/logs/feishu-docs-sync.log`，严禁污染 MCP stdout/stderr）。
pub fn init_file_logger(data_dir: &Path) {
    let logs_dir = data_dir.join("logs");
    if fs::create_dir_all(&logs_dir).is_ok() {
        let path = logs_dir.join("feishu-docs-sync.log");
        if let Ok(mut guard) = log_slot().lock() {
            *guard = Some(path);
        }
    }
}

pub fn log_line(level: &str, scope: &str, message: &str) {
    let path = log_slot().lock().ok().and_then(|g| g.clone());
    let Some(path) = path else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let ts = Utc::now().to_rfc3339();
        let _ = writeln!(file, "[{ts}] [{level}] [{scope}] {message}");
    }
}

pub fn info(scope: &str, message: &str) {
    log_line("INFO", scope, message);
}

pub fn warn(scope: &str, message: &str) {
    log_line("WARN", scope, message);
}

pub fn error(scope: &str, message: &str) {
    log_line("ERROR", scope, message);
}
