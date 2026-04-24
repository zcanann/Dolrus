use std::backtrace::Backtrace;
use std::fs;
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{SystemTime, UNIX_EPOCH};

static INSTALL_PANIC_HOOK: Once = Once::new();

pub fn install_panic_failure_report_hook() {
    INSTALL_PANIC_HOOK.call_once(|| {
        let previous_hook = panic::take_hook();
        panic::set_hook(Box::new(move |panic_info| {
            write_panic_failure_report(panic_info);
            previous_hook(panic_info);
        }));
    });
}

pub fn write_live_gba_session_failure_report(
    rom_path: &str,
    worker_error_message: &str,
) -> Option<PathBuf> {
    let report_contents = format!("Live GBA session failure\nROM: {rom_path}\n\nError:\n{worker_error_message}\n");
    write_failure_report("gba-session-failure", &report_contents)
}

pub fn write_process_failure_report(error_message: &str) -> Option<PathBuf> {
    let report_contents = format!("App desktop failure\n\nError:\n{error_message}\n");
    write_failure_report("app-desktop-failure", &report_contents)
}

fn write_panic_failure_report(panic_info: &PanicHookInfo<'_>) {
    let panic_location = panic_info
        .location()
        .map(|location| format!("{}:{}:{}", location.file(), location.line(), location.column()))
        .unwrap_or_else(|| "<unknown>".to_string());
    let panic_message = panic_info
        .payload()
        .downcast_ref::<&str>()
        .map(|message| (*message).to_string())
        .or_else(|| panic_info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic payload".to_string());
    let current_thread = std::thread::current();
    let thread_name = current_thread.name().unwrap_or("<unnamed>");
    let backtrace = Backtrace::force_capture();
    let report_contents =
        format!("App desktop panic\nThread: {thread_name}\nLocation: {panic_location}\n\nMessage:\n{panic_message}\n\nBacktrace:\n{backtrace}\n");
    let _ = write_failure_report("app-desktop-panic", &report_contents);
}

fn write_failure_report(
    file_name_prefix: &str,
    report_contents: &str,
) -> Option<PathBuf> {
    let report_directory = default_failure_report_directory();
    fs::create_dir_all(&report_directory).ok()?;
    let timestamp_millis = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_millis();
    let report_path = report_directory.join(format!("{file_name_prefix}-{timestamp_millis}.txt"));
    fs::write(&report_path, report_contents).ok()?;
    Some(report_path)
}

fn default_failure_report_directory() -> PathBuf {
    let current_directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    resolve_failure_report_directory(&current_directory)
}

fn resolve_failure_report_directory(current_directory: &Path) -> PathBuf {
    for ancestor in current_directory.ancestors() {
        let candidate = ancestor.join("session_logs");
        if candidate.is_dir() {
            return candidate.join("runtime_failures");
        }
    }

    current_directory.join("runtime_failures")
}

#[cfg(test)]
mod tests {
    use super::resolve_failure_report_directory;
    use std::path::{Path, PathBuf};

    #[test]
    fn resolve_failure_report_directory_falls_back_to_current_directory() {
        let current_directory = Path::new("C:/NoSessionLogs/Dolrus/dolrus");

        assert_eq!(
            resolve_failure_report_directory(current_directory),
            PathBuf::from("C:/NoSessionLogs/Dolrus/dolrus/runtime_failures")
        );
    }
}
