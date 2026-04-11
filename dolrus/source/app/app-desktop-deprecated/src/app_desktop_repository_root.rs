use std::path::{Path, PathBuf};

const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const REPOSITORY_MARKER_FILE_NAME: &str = "AGENTS.md";

pub(crate) fn current_executable_directory() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|current_executable_path| current_executable_path.parent().map(Path::to_path_buf))
}

pub(crate) fn discover_repository_root(
    working_directory: &Path,
    additional_search_root: Option<&Path>,
) -> Option<PathBuf> {
    discover_repository_root_from_search_roots(std::iter::once(working_directory).chain(additional_search_root))
}

fn discover_repository_root_from_search_roots<'path>(search_roots: impl IntoIterator<Item = &'path Path>) -> Option<PathBuf> {
    for search_root in search_roots {
        for candidate_directory in search_root.ancestors() {
            let agents_file_path = candidate_directory.join(REPOSITORY_MARKER_FILE_NAME);
            let game_library_directory = candidate_directory.join(GAME_LIBRARY_DIRECTORY_NAME);
            if agents_file_path.is_file() && game_library_directory.is_dir() {
                return Some(candidate_directory.to_path_buf());
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::discover_repository_root;

    #[test]
    fn discovers_the_repository_root_from_an_additional_executable_search_root() {
        let temporary_repository_root = create_temporary_repository_layout("repo-root-fallback");
        let isolated_working_directory = temporary_repository_root
            .parent()
            .unwrap()
            .join("dolrus-app-desktop-outside-repo");
        let executable_directory = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("debug");

        fs::create_dir_all(&isolated_working_directory).unwrap();
        fs::create_dir_all(&executable_directory).unwrap();

        let repository_root = discover_repository_root(&isolated_working_directory, Some(&executable_directory)).unwrap();

        assert_eq!(repository_root, temporary_repository_root);

        fs::remove_dir_all(&isolated_working_directory).unwrap();
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root =
            std::env::temp_dir().join(format!("dolrus-app-desktop-repository-root-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }
}
