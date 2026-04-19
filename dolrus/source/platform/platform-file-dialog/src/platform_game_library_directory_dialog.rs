use std::path::{Path, PathBuf};

use common_errors::DolrusError;

const CALLER_LABEL_PLATFORM_FILE_DIALOG: &str = "platform-file-dialog";
const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const GAME_LIBRARY_DIRECTORY_DIALOG_TITLE: &str = "Select Game Library Folder";

pub fn pick_game_library_directory(working_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    pick_game_library_directory_with_picker(working_directory, pick_game_library_directory_with_native_dialog)
}

fn pick_game_library_directory_with_picker<DirectoryPicker>(
    working_directory: &Path,
    directory_picker: DirectoryPicker,
) -> Result<Option<PathBuf>, DolrusError>
where
    DirectoryPicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
{
    let initial_directory = resolve_default_game_library_directory(working_directory);
    let Some(selected_directory_path) = directory_picker(&initial_directory)? else {
        return Ok(None);
    };

    if !selected_directory_path.is_dir() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_PLATFORM_FILE_DIALOG} could not use the selected game library directory '{}' because it does not exist",
            selected_directory_path.display()
        )));
    }

    Ok(Some(selected_directory_path))
}

fn pick_game_library_directory_with_native_dialog(initial_directory: &Path) -> Result<Option<PathBuf>, DolrusError> {
    Ok(rfd::FileDialog::new()
        .set_title(GAME_LIBRARY_DIRECTORY_DIALOG_TITLE)
        .set_directory(initial_directory)
        .pick_folder())
}

fn resolve_default_game_library_directory(working_directory: &Path) -> PathBuf {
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

    use super::pick_game_library_directory_with_picker;

    #[test]
    fn pick_game_library_directory_uses_the_repo_game_library_as_the_initial_directory() {
        let temporary_repository_root = create_temporary_repository_layout("picker-initial-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let selected_directory_path = pick_game_library_directory_with_picker(&nested_working_directory, |initial_directory| {
            assert_eq!(initial_directory, temporary_repository_root.join("game_library").as_path());
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_directory_path, None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_game_library_directory_returns_the_selected_existing_directory() {
        let temporary_repository_root = create_temporary_repository_layout("picker-selected-directory");
        let working_directory = temporary_repository_root.join("dolrus");
        let selected_directory_path = temporary_repository_root.join("external-library");
        fs::create_dir_all(&selected_directory_path).unwrap();

        let picked_directory_path =
            pick_game_library_directory_with_picker(&working_directory, |_initial_directory| Ok(Some(selected_directory_path.clone()))).unwrap();

        assert_eq!(picked_directory_path, Some(selected_directory_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_game_library_directory_rejects_missing_selected_directories() {
        let temporary_repository_root = create_temporary_repository_layout("picker-missing-directory");
        let working_directory = temporary_repository_root.join("dolrus");
        let missing_directory_path = temporary_repository_root.join("missing-library");

        let error =
            pick_game_library_directory_with_picker(&working_directory, |_initial_directory| Ok(Some(missing_directory_path.clone()))).unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "platform-file-dialog could not use the selected game library directory '{}' because it does not exist",
                missing_directory_path.display()
            )
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn pick_game_library_directory_falls_back_to_the_working_directory_when_no_repo_root_exists() {
        let temporary_working_directory = create_temporary_working_directory("picker-fallback-directory");

        let selected_directory_path = pick_game_library_directory_with_picker(&temporary_working_directory, |initial_directory| {
            assert_eq!(initial_directory, temporary_working_directory.as_path());
            Ok(None)
        })
        .unwrap();

        assert_eq!(selected_directory_path, None);

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-platform-file-dialog-{test_name}-{}-{unique_suffix}", std::process::id()));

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
