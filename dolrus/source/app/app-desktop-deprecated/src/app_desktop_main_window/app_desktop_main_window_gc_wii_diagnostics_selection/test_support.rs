use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn create_temporary_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_directory = std::env::temp_dir().join(format!(
        "dolrus-app-desktop-gc-wii-selection-{test_name}-{}-{unique_suffix}",
        std::process::id()
    ));

    if temporary_directory.exists() {
        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    fs::create_dir_all(&temporary_directory).unwrap();

    temporary_directory
}

pub(super) fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_repository_root = std::env::temp_dir().join(format!(
        "dolrus-app-desktop-gc-wii-selection-repo-{test_name}-{}-{unique_suffix}",
        std::process::id()
    ));

    if temporary_repository_root.exists() {
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
    fs::create_dir_all(temporary_repository_root.join("dolrus")).unwrap();
    fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

    temporary_repository_root
}
