use chrono::Utc;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

const LOG_FILE_NAME: &str = "rustyget-startup.log";
const OLD_LOG_FILE_NAME: &str = "rustyget-startup.log.old";
const SENTINEL_FILE_NAME: &str = "startup.pending";
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

struct LoggerState {
    log_dir: PathBuf,
    log_path: PathBuf,
    file: File,
}

static LOGGER: OnceLock<Mutex<LoggerState>> = OnceLock::new();
static FIRST_FRAME_RENDERED: AtomicBool = AtomicBool::new(false);
static IN_RECOVERABLE_ATTEMPT: AtomicBool = AtomicBool::new(false);
static LAST_PANIC: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn last_panic_slot() -> &'static Mutex<Option<String>> {
    LAST_PANIC.get_or_init(|| Mutex::new(None))
}

/// Initialize the persistent, flushed startup log file and tracing subscriber.
/// Returns the resolved log file path if opening a writable log succeeded.
pub fn init_logging(primary_data_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        primary_data_dir.join("logs"),
        std::env::temp_dir().join("RustyGet").join("logs"),
    ];

    for dir in &candidates {
        if let Ok((path, file)) = open_log_file(dir) {
            let _ = LOGGER.set(Mutex::new(LoggerState {
                log_dir: dir.clone(),
                log_path: path.clone(),
                file,
            }));
            init_tracing_subscriber();
            return Some(path);
        }
    }

    init_tracing_subscriber();
    None
}

fn open_log_file(dir: &Path) -> io::Result<(PathBuf, File)> {
    fs::create_dir_all(dir)?;
    let path = dir.join(LOG_FILE_NAME);
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_LOG_BYTES {
            let old = dir.join(OLD_LOG_FILE_NAME);
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&path, &old);
        }
    }
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    Ok((path, file))
}

struct FileMakeWriter;

struct FileGuard;

impl Write for FileGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(lock) = LOGGER.get() {
            if let Ok(mut state) = lock.lock() {
                let _ = state.file.write_all(buf);
                let _ = state.file.flush();
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(lock) = LOGGER.get() {
            if let Ok(mut state) = lock.lock() {
                let _ = state.file.flush();
            }
        }
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for FileMakeWriter {
    type Writer = FileGuard;

    fn make_writer(&'a self) -> Self::Writer {
        FileGuard
    }
}

fn init_tracing_subscriber() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,wgpu_core=warn,wgpu_hal=info,egui_glow=info,eframe=info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_target(true)
        .with_writer(FileMakeWriter)
        .try_init();
}

/// Return the path to the active startup log file, if initialized.
pub fn log_file_path() -> Option<PathBuf> {
    LOGGER
        .get()
        .and_then(|l| l.lock().ok().map(|s| s.log_path.clone()))
}

/// Append a timestamped diagnostic line directly to the log file and flush immediately.
pub fn log_line(level: &str, message: &str) {
    let ts = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let formatted = format!("[{ts}] [{level}] {message}\n");
    if let Some(lock) = LOGGER.get() {
        if let Ok(mut state) = lock.lock() {
            let _ = state.file.write_all(formatted.as_bytes());
            let _ = state.file.flush();
        }
    }
}

pub fn log_info(message: impl AsRef<str>) {
    log_line("INFO", message.as_ref());
}

pub fn log_warn(message: impl AsRef<str>) {
    log_line("WARN", message.as_ref());
}

pub fn log_error(message: impl AsRef<str>) {
    log_line("ERROR", message.as_ref());
}

/// Check if a previous startup left an un-cleared sentinel (indicating an abnormal exit or
/// native driver crash before the first frame rendered), and remove it.
pub fn take_previous_crash_sentinel() -> Option<String> {
    let path = sentinel_path()?;
    if !path.exists() {
        return None;
    }
    let content = fs::read_to_string(&path).ok().map(|s| s.trim().to_string());
    let _ = fs::remove_file(&path);
    content.filter(|s| !s.is_empty())
}

/// Record the current startup stage on disk so even a hard native crash (e.g. GPU driver
/// access violation) is detected on the next launch.
pub fn mark_startup_pending(stage: &str) {
    if let Some(path) = sentinel_path() {
        let ts = Utc::now().to_rfc3339();
        let body = format!("{ts} | {stage}\n");
        if let Ok(mut f) = File::create(&path) {
            let _ = f.write_all(body.as_bytes());
            let _ = f.flush();
        }
    }
}

/// Clear the startup sentinel and record that the first UI frame rendered successfully.
pub fn mark_first_frame_rendered() {
    if !FIRST_FRAME_RENDERED.swap(true, Ordering::SeqCst) {
        if let Some(path) = sentinel_path() {
            let _ = fs::remove_file(&path);
        }
        log_info("First UI frame rendered successfully.");
    }
}

pub fn has_rendered_first_frame() -> bool {
    FIRST_FRAME_RENDERED.load(Ordering::SeqCst)
}

/// Toggle whether panics are currently occurring inside a `catch_unwind` recovery attempt
/// (so we still log them without popping up premature dialogs).
pub fn set_recoverable_attempt(active: bool) {
    IN_RECOVERABLE_ATTEMPT.store(active, Ordering::SeqCst);
}

/// Retrieve and clear the last captured panic summary, if any.
pub fn take_last_panic() -> Option<String> {
    last_panic_slot().lock().ok().and_then(|mut s| s.take())
}

fn sentinel_path() -> Option<PathBuf> {
    LOGGER
        .get()
        .and_then(|l| l.lock().ok().map(|s| s.log_dir.join(SENTINEL_FILE_NAME)))
}

/// Install a global panic hook that always flushes panic details (including location and
/// backtrace) to the startup log file before aborting or unwinding.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let bt = std::backtrace::Backtrace::force_capture();
        let summary = format!("thread '{thread_name}' panicked at {location}: {payload}");
        if let Ok(mut slot) = last_panic_slot().lock() {
            *slot = Some(summary.clone());
        }
        log_error(format!("PANIC: {summary}\nBacktrace:\n{bt}"));

        // If a panic escapes on a non-recoverable main path before the window opened,
        // wait for main() to show the dialog; for background threads we already logged it.
        if !IN_RECOVERABLE_ATTEMPT.load(Ordering::SeqCst) {
            let _ = writeln!(io::stderr(), "RustyGet panic: {summary}");
        }
    }));
}

/// Safely write a line to stdout without panicking when stdout is detached or closed
/// (as happens under `#![windows_subsystem = "windows"]` in PowerShell / double-click).
pub fn safe_stdout_println(line: &str) {
    let mut out = io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// Log a fatal startup error, write it to stderr safely, and optionally display a native
/// Windows error dialog so launch failures are never silent.
pub fn report_fatal_error(title: &str, message: &str, show_dialog: bool) {
    let log_hint = log_file_path()
        .map(|p| format!("\n\nDiagnostic log saved to:\n{}", p.display()))
        .unwrap_or_default();
    let full = format!("{message}{log_hint}");
    log_error(format!("FATAL: {message}"));
    let _ = writeln!(io::stderr(), "{title}: {full}");

    if show_dialog {
        #[cfg(windows)]
        show_windows_message_box(title, &full);
    }
}

#[cfg(windows)]
fn show_windows_message_box(title: &str, message: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let title_w: Vec<u16> = OsStr::new(title).encode_wide().chain(Some(0)).collect();
    let msg_w: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            msg_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn writes_and_rotates_log_file() {
        let dir = tempdir().unwrap();
        let (path, mut file) = open_log_file(dir.path()).unwrap();
        writeln!(file, "hello").unwrap();
        file.flush().unwrap();
        assert!(path.exists());
        assert_eq!(fs::read_to_string(&path).unwrap().trim(), "hello");

        // Force rotation by writing > MAX_LOG_BYTES
        let big = vec![b'x'; (MAX_LOG_BYTES + 128) as usize];
        file.write_all(&big).unwrap();
        file.flush().unwrap();
        drop(file);

        let (path2, _) = open_log_file(dir.path()).unwrap();
        assert_eq!(path2, path);
        assert!(dir.path().join(OLD_LOG_FILE_NAME).exists());
        assert_eq!(fs::metadata(&path2).unwrap().len(), 0);
    }
}
