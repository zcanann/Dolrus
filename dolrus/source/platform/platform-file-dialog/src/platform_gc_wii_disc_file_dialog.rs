use std::path::{Path, PathBuf};

use common_errors::DolrusError;

const CALLER_LABEL_PLATFORM_FILE_DIALOG: &str = "platform-file-dialog";
const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const GC_WII_DISC_FILE_DIALOG_TITLE: &str = "Open GameCube/Wii Disc";
const GC_WII_DISC_FILE_EXTENSIONS: [&str; 4] = ["iso", "gcm", "wbfs", "ciso"];
const GAMECUBE_IPL_FILE_DIALOG_TITLE: &str = "Open GameCube IPL Dump";

pub fn pick_gc_wii_disc_file_path(working_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    pick_gc_wii_disc_file_path_with_picker(working_directory, pick_gc_wii_disc_file_path_with_native_dialog)
}

pub fn pick_gamecube_ipl_file_path(working_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    pick_gamecube_ipl_file_path_with_picker(working_directory, pick_gamecube_ipl_file_path_with_native_dialog)
}

fn pick_gc_wii_disc_file_path_with_picker<FilePicker>(
    working_directory: &Path,
    file_picker: FilePicker,
) -> Result<Option<PathBuf>, DolrusError>
where
    FilePicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
{
    let initial_directory = resolve_default_gc_wii_picker_directory(working_directory);
    let Some(selected_disc_file_path) = file_picker(&initial_directory)? else {
        return Ok(None);
    };
    validate_selected_gc_wii_disc_file_path(&selected_disc_file_path)?;

    Ok(Some(selected_disc_file_path))
}

fn pick_gamecube_ipl_file_path_with_picker<FilePicker>(
    working_directory: &Path,
    file_picker: FilePicker,
) -> Result<Option<PathBuf>, DolrusError>
where
    FilePicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
{
    let initial_directory = resolve_default_gc_wii_picker_directory(working_directory);
    let Some(selected_ipl_file_path) = file_picker(&initial_directory)? else {
        return Ok(None);
    };
    validate_selected_gamecube_ipl_file_path(&selected_ipl_file_path)?;

    Ok(Some(selected_ipl_file_path))
}

fn pick_gc_wii_disc_file_path_with_native_dialog(initial_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    Ok(rfd::FileDialog::new()
        .set_title(GC_WII_DISC_FILE_DIALOG_TITLE)
        .add_filter("GameCube/Wii Disc Image", &GC_WII_DISC_FILE_EXTENSIONS)
        .set_directory(initial_directory)
        .pick_file())
}

fn pick_gamecube_ipl_file_path_with_native_dialog(initial_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    Ok(rfd::FileDialog::new()
        .set_title(GAMECUBE_IPL_FILE_DIALOG_TITLE)
        .set_directory(initial_directory)
        .pick_file())
}

fn validate_selected_gc_wii_disc_file_path(selected_disc_file_path: &Path) -> Result<(), DolrusError> {
    if !selected_disc_file_path.is_file() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_PLATFORM_FILE_DIALOG} could not use the selected GC/Wii disc file '{}' because it does not exist",
            selected_disc_file_path.display()
        )));
    }

    Ok(())
}

fn validate_selected_gamecube_ipl_file_path(selected_ipl_file_path: &Path) -> Result<(), DolrusError> {
    if !selected_ipl_file_path.is_file() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_PLATFORM_FILE_DIALOG} could not use the selected GameCube IPL file '{}' because it does not exist",
            selected_ipl_file_path.display()
        )));
    }

    Ok(())
}

fn resolve_default_gc_wii_picker_directory(working_directory: &Path) -> PathBuf {
    discover_repository_root(working_directory)
        .map(|repository_root| repository_root.join(GAME_LIBRARY_DIRECTORY_NAME))
        .filter(|game_library_directory| game_library_directory.is_dir())
        .unwrap_or_else(|| working_directory.to_path_buf())
}

fn discover_repository_root(working_directory: &Path) -> Option<PathBuf> {
    for candidate_directory in working_directory.ancestors() {
        let agents_file_path = candidate_directory.join("AGENTS.md");
        let game_library_directory = candidate_directory.join(GAME_LIBRARY_DIRECTORY_NAME);
        if agents_file_path.is_file() && game_library_directory.is_dir() {
            return Some(candidate_directory.to_path_buf());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{pick_gamecube_ipl_file_path_with_picker, pick_gc_wii_disc_file_path_with_picker};

    #[test]
    fn pick_gc_wii_disc_file_path_uses_the_repo_game_library_as_the_initial_directory() {
        let temporary_repository_root = create_temporary_repository_layout("picker-initial-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let selected_disc_file_path = pick_gc_wii_disc_file_path_with_picker(&nested_working_directory, |initial_directory| {
            assert_eq!(initial_directory, temporary_repository_root.join("game_library").as_path());
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_disc_file_path, None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gc_wii_disc_file_path_returns_the_selected_existing_file() {
        let temporary_repository_root = create_temporary_repository_layout("picker-selected-file");
        let working_directory = temporary_repository_root.join("dolrus");
        let selected_disc_file_path = temporary_repository_root
            .join("external-discs")
            .join("Wind Waker.gcm");

        fs::create_dir_all(selected_disc_file_path.parent().unwrap()).unwrap();
        fs::write(&selected_disc_file_path, [0x00; 32]).unwrap();

        let picked_disc_file_path =
            pick_gc_wii_disc_file_path_with_picker(&working_directory, |_initial_directory| Ok(Some(selected_disc_file_path.clone()))).unwrap();

        assert_eq!(picked_disc_file_path, Some(selected_disc_file_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gc_wii_disc_file_path_rejects_missing_selected_files() {
        let temporary_repository_root = create_temporary_repository_layout("picker-missing-file");
        let working_directory = temporary_repository_root.join("dolrus");
        let missing_disc_file_path = temporary_repository_root
            .join("external-discs")
            .join("Missing.iso");

        let error = pick_gc_wii_disc_file_path_with_picker(&working_directory, |_initial_directory| Ok(Some(missing_disc_file_path.clone()))).unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "platform-file-dialog could not use the selected GC/Wii disc file '{}' because it does not exist",
                missing_disc_file_path.display()
            )
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gc_wii_disc_file_path_falls_back_to_the_working_directory_when_no_repo_root_exists() {
        let temporary_working_directory = create_temporary_working_directory("picker-fallback-directory");

        let selected_disc_file_path = pick_gc_wii_disc_file_path_with_picker(&temporary_working_directory, |initial_directory| {
            assert_eq!(initial_directory, temporary_working_directory.as_path());
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_disc_file_path, None);

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    #[test]
    fn pick_gamecube_ipl_file_path_uses_the_repo_game_library_as_the_initial_directory() {
        let temporary_repository_root = create_temporary_repository_layout("ipl-picker-initial-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let selected_ipl_file_path = pick_gamecube_ipl_file_path_with_picker(&nested_working_directory, |initial_directory| {
            assert_eq!(initial_directory, temporary_repository_root.join("game_library").as_path());
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_ipl_file_path, None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gamecube_ipl_file_path_returns_the_selected_existing_file() {
        let temporary_repository_root = create_temporary_repository_layout("ipl-picker-selected-file");
        let working_directory = temporary_repository_root.join("dolrus");
        let selected_ipl_file_path = temporary_repository_root.join("firmware").join("gc-ipl.bin");

        fs::create_dir_all(selected_ipl_file_path.parent().unwrap()).unwrap();
        fs::write(&selected_ipl_file_path, [0xAA; 32]).unwrap();

        let picked_ipl_file_path =
            pick_gamecube_ipl_file_path_with_picker(&working_directory, |_initial_directory| Ok(Some(selected_ipl_file_path.clone()))).unwrap();

        assert_eq!(picked_ipl_file_path, Some(selected_ipl_file_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gamecube_ipl_file_path_rejects_missing_selected_files() {
        let temporary_repository_root = create_temporary_repository_layout("ipl-picker-missing-file");
        let working_directory = temporary_repository_root.join("dolrus");
        let missing_ipl_file_path = temporary_repository_root
            .join("firmware")
            .join("missing-ipl.bin");

        let error = pick_gamecube_ipl_file_path_with_picker(&working_directory, |_initial_directory| Ok(Some(missing_ipl_file_path.clone()))).unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "platform-file-dialog could not use the selected GameCube IPL file '{}' because it does not exist",
                missing_ipl_file_path.display()
            )
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gamecube_ipl_file_path_falls_back_to_the_working_directory_when_no_repo_root_exists() {
        let temporary_working_directory = create_temporary_working_directory("ipl-picker-fallback-directory");

        let selected_ipl_file_path = pick_gamecube_ipl_file_path_with_picker(&temporary_working_directory, |initial_directory| {
            assert_eq!(initial_directory, temporary_working_directory.as_path());
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_ipl_file_path, None);

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root =
            std::env::temp_dir().join(format!("dolrus-platform-file-dialog-gc-wii-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }

    fn create_temporary_working_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_working_directory = std::env::temp_dir().join(format!(
            "dolrus-platform-file-dialog-gc-wii-working-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_working_directory.exists() {
            fs::remove_dir_all(&temporary_working_directory).unwrap();
        }

        fs::create_dir_all(&temporary_working_directory).unwrap();

        temporary_working_directory
    }
}
