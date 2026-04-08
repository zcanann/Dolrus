use std::path::{Path, PathBuf};

use common_errors::DolrusError;

const CALLER_LABEL_PLATFORM_FILE_DIALOG: &str = "platform-file-dialog";
const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const GBA_GAME_LIBRARY_DIRECTORY_NAME: &str = "gba";
const GBA_ROM_FILE_DIALOG_TITLE: &str = "Open GBA ROM";
const GBA_ROM_FILE_EXTENSIONS: [&str; 3] = ["gba", "agb", "bin"];

pub fn pick_gba_rom_file_paths(working_directory: &Path) -> Result<Option<Vec<PathBuf>>, DolrusError> {
    pick_gba_rom_file_paths_with_picker(working_directory, pick_gba_rom_file_paths_with_native_dialog)
}

pub fn pick_gba_rom_file_path(working_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    pick_gba_rom_file_path_with_picker(working_directory, pick_gba_rom_file_path_with_native_dialog)
}

fn pick_gba_rom_file_paths_with_picker<FilePicker>(
    working_directory: &Path,
    file_picker: FilePicker,
) -> Result<Option<Vec<PathBuf>>, DolrusError>
where
    FilePicker: FnOnce(&Path) -> Result<Option<Vec<PathBuf>>, DolrusError>,
{
    let initial_directory = resolve_default_gba_picker_directory(working_directory);
    let Some(selected_rom_file_paths) = file_picker(&initial_directory)? else {
        return Ok(None);
    };
    if selected_rom_file_paths.is_empty() {
        return Ok(None);
    }

    validate_selected_gba_rom_file_paths(&selected_rom_file_paths)?;

    Ok(Some(selected_rom_file_paths))
}

fn pick_gba_rom_file_path_with_picker<FilePicker>(
    working_directory: &Path,
    file_picker: FilePicker,
) -> Result<Option<PathBuf>, DolrusError>
where
    FilePicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
{
    let initial_directory = resolve_default_gba_picker_directory(working_directory);
    let Some(selected_rom_file_path) = file_picker(&initial_directory)? else {
        return Ok(None);
    };
    validate_selected_gba_rom_file_paths(std::slice::from_ref(&selected_rom_file_path))?;

    Ok(Some(selected_rom_file_path))
}

fn pick_gba_rom_file_path_with_native_dialog(initial_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    Ok(rfd::FileDialog::new()
        .set_title(GBA_ROM_FILE_DIALOG_TITLE)
        .add_filter("Game Boy Advance ROM", &GBA_ROM_FILE_EXTENSIONS)
        .set_directory(initial_directory)
        .pick_file())
}

fn pick_gba_rom_file_paths_with_native_dialog(initial_directory: &Path) -> Result<Option<Vec<PathBuf>>, DolrusError> {
    Ok(rfd::FileDialog::new()
        .set_title(GBA_ROM_FILE_DIALOG_TITLE)
        .add_filter("Game Boy Advance ROM", &GBA_ROM_FILE_EXTENSIONS)
        .set_directory(initial_directory)
        .pick_files())
}

fn validate_selected_gba_rom_file_paths(selected_rom_file_paths: &[PathBuf]) -> Result<(), DolrusError> {
    for selected_rom_file_path in selected_rom_file_paths {
        if !selected_rom_file_path.is_file() {
            return Err(DolrusError::new(format!(
                "{CALLER_LABEL_PLATFORM_FILE_DIALOG} could not use the selected GBA ROM file '{}' because it does not exist",
                selected_rom_file_path.display()
            )));
        }
    }

    Ok(())
}

fn resolve_default_gba_picker_directory(working_directory: &Path) -> PathBuf {
    discover_repository_root(working_directory)
        .map(|repository_root| {
            repository_root
                .join(GAME_LIBRARY_DIRECTORY_NAME)
                .join(GBA_GAME_LIBRARY_DIRECTORY_NAME)
        })
        .filter(|gba_game_library_directory| gba_game_library_directory.is_dir())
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

    use super::{pick_gba_rom_file_path_with_picker, pick_gba_rom_file_paths_with_picker};

    #[test]
    fn pick_gba_rom_file_paths_uses_the_repo_gba_game_library_as_the_initial_directory() {
        let temporary_repository_root = create_temporary_repository_layout("picker-files-initial-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let selected_rom_file_paths = pick_gba_rom_file_paths_with_picker(&nested_working_directory, |initial_directory| {
            assert_eq!(
                initial_directory,
                temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .as_path()
            );
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_rom_file_paths, None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gba_rom_file_paths_returns_all_selected_existing_files() {
        let temporary_repository_root = create_temporary_repository_layout("picker-files-selected");
        let working_directory = temporary_repository_root.join("dolrus");
        let first_rom_file_path = temporary_repository_root
            .join("external-roms")
            .join("Golden Sun.gba");
        let second_rom_file_path = temporary_repository_root
            .join("external-roms")
            .join("Metroid Fusion.gba");

        fs::create_dir_all(first_rom_file_path.parent().unwrap()).unwrap();
        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let picked_rom_file_paths = pick_gba_rom_file_paths_with_picker(&working_directory, |_initial_directory| {
            Ok(Some(vec![first_rom_file_path.clone(), second_rom_file_path.clone()]))
        })
        .unwrap();

        assert_eq!(picked_rom_file_paths, Some(vec![first_rom_file_path, second_rom_file_path]));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gba_rom_file_paths_rejects_missing_selected_files() {
        let temporary_repository_root = create_temporary_repository_layout("picker-files-missing");
        let working_directory = temporary_repository_root.join("dolrus");
        let missing_rom_file_path = temporary_repository_root
            .join("external-roms")
            .join("Missing.gba");

        let error = pick_gba_rom_file_paths_with_picker(&working_directory, |_initial_directory| Ok(Some(vec![missing_rom_file_path.clone()]))).unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "platform-file-dialog could not use the selected GBA ROM file '{}' because it does not exist",
                missing_rom_file_path.display()
            )
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gba_rom_file_path_uses_the_repo_gba_game_library_as_the_initial_directory() {
        let temporary_repository_root = create_temporary_repository_layout("picker-initial-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let selected_rom_file_path = pick_gba_rom_file_path_with_picker(&nested_working_directory, |initial_directory| {
            assert_eq!(
                initial_directory,
                temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .as_path()
            );
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_rom_file_path, None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gba_rom_file_path_returns_the_selected_existing_file() {
        let temporary_repository_root = create_temporary_repository_layout("picker-selected-file");
        let working_directory = temporary_repository_root.join("dolrus");
        let selected_rom_file_path = temporary_repository_root
            .join("external-roms")
            .join("Golden Sun.gba");

        fs::create_dir_all(selected_rom_file_path.parent().unwrap()).unwrap();
        fs::write(&selected_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let picked_rom_file_path =
            pick_gba_rom_file_path_with_picker(&working_directory, |_initial_directory| Ok(Some(selected_rom_file_path.clone()))).unwrap();

        assert_eq!(picked_rom_file_path, Some(selected_rom_file_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gba_rom_file_path_rejects_missing_selected_files() {
        let temporary_repository_root = create_temporary_repository_layout("picker-missing-file");
        let working_directory = temporary_repository_root.join("dolrus");
        let missing_rom_file_path = temporary_repository_root
            .join("external-roms")
            .join("Missing.gba");

        let error = pick_gba_rom_file_path_with_picker(&working_directory, |_initial_directory| Ok(Some(missing_rom_file_path.clone()))).unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "platform-file-dialog could not use the selected GBA ROM file '{}' because it does not exist",
                missing_rom_file_path.display()
            )
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_gba_rom_file_path_falls_back_to_the_working_directory_when_no_repo_root_exists() {
        let temporary_working_directory = create_temporary_working_directory("picker-fallback-directory");

        let selected_rom_file_path = pick_gba_rom_file_path_with_picker(&temporary_working_directory, |initial_directory| {
            assert_eq!(initial_directory, temporary_working_directory.as_path());
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_rom_file_path, None);

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-platform-file-dialog-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }

    fn create_temporary_working_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_working_directory = std::env::temp_dir().join(format!(
            "dolrus-platform-file-dialog-working-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_working_directory.exists() {
            fs::remove_dir_all(&temporary_working_directory).unwrap();
        }

        fs::create_dir_all(&temporary_working_directory).unwrap();

        temporary_working_directory
    }
}
