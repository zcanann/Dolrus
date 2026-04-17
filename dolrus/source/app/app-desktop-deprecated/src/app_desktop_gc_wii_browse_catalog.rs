use std::path::{Path, PathBuf};

use app_gc_wii_game_library::list_game_library_gc_wii_disc_paths;
use common_errors::DolrusError;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AppDesktopGcWiiBrowseCatalog {
    pub(crate) disc_entries: Vec<AppDesktopGcWiiBrowseEntry>,
    pub(crate) unavailable_reason: Option<String>,
}

impl AppDesktopGcWiiBrowseCatalog {
    pub fn disc_entries(&self) -> &[AppDesktopGcWiiBrowseEntry] {
        &self.disc_entries
    }

    pub fn game_library_disc_query_for_path(
        &self,
        disc_file_path: &Path,
    ) -> Option<&str> {
        self.disc_entries
            .iter()
            .find(|browse_entry| browse_entry.disc_file_path() == disc_file_path)
            .map(AppDesktopGcWiiBrowseEntry::disc_file_name)
    }

    pub fn unavailable_reason(&self) -> Option<&str> {
        self.unavailable_reason.as_deref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGcWiiBrowseEntry {
    pub(crate) disc_file_name: String,
    pub(crate) disc_file_path: PathBuf,
}

impl AppDesktopGcWiiBrowseEntry {
    pub fn disc_file_name(&self) -> &str {
        &self.disc_file_name
    }

    pub fn disc_file_path(&self) -> &Path {
        &self.disc_file_path
    }

    pub fn browse_subtitle(&self) -> String {
        self.disc_file_path
            .parent()
            .map(|parent_directory| parent_directory.display().to_string())
            .unwrap_or_default()
    }

    pub fn browse_status(&self) -> &'static str {
        match self
            .disc_file_path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase())
            .as_deref()
        {
            Some("gcm") => "GameCube",
            Some("wbfs") => "Wii WBFS",
            Some("ciso") => "Compressed ISO",
            _ => "Optical Disc",
        }
    }

    pub fn browse_hover_details(&self) -> String {
        format!("Disc: {}\nFormat: {}", self.disc_file_path.display(), self.browse_status())
    }
}

pub fn load_gc_wii_game_library_browse_catalog(working_directory: &Path) -> Result<AppDesktopGcWiiBrowseCatalog, DolrusError> {
    let (disc_paths, unavailable_reason) = match list_game_library_gc_wii_disc_paths(working_directory) {
        Ok(disc_paths) => (disc_paths, None),
        Err(error) if browse_catalog_unavailable_reason(&error).is_some() => {
            let unavailable_reason = browse_catalog_unavailable_reason(&error);
            log::warn!(
                "app-desktop is opening with an empty repo GC/Wii browse catalog because the repo library is currently unavailable from '{}': {}",
                working_directory.display(),
                error
            );
            (Vec::new(), unavailable_reason)
        }
        Err(error) => return Err(error),
    };
    let disc_entries = disc_paths
        .into_iter()
        .filter_map(|disc_file_path| {
            let disc_file_name = disc_file_path.file_name()?.to_str()?.to_owned();
            Some(AppDesktopGcWiiBrowseEntry {
                disc_file_name,
                disc_file_path,
            })
        })
        .collect();

    Ok(AppDesktopGcWiiBrowseCatalog {
        disc_entries,
        unavailable_reason,
    })
}

fn browse_catalog_unavailable_reason(error: &DolrusError) -> Option<String> {
    let error_message = error.message();

    if error_message.starts_with("app-gc-wii-game-library could not find the repo root while resolving while listing repo game-library GC/Wii discs") {
        return Some("Launch Dolrus from inside the repository to browse repo GC/Wii discs, or use Pick Disc for a direct image.".to_owned());
    }

    if error_message.starts_with("app-gc-wii-game-library could not find the repo game-library GC/Wii directory at '") {
        return Some("The repo `game_library` directory is missing. Create or restore it, then refresh the GC/Wii library.".to_owned());
    }

    None
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_errors::DolrusError;

    use super::{browse_catalog_unavailable_reason, load_gc_wii_game_library_browse_catalog};

    #[test]
    fn load_gc_wii_game_library_browse_catalog_returns_sorted_repo_disc_entries() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let game_library_directory = temporary_repository_root.join("game_library");
        let first_disc_file_path = game_library_directory.join("Resident Evil 4.iso");
        let second_disc_file_path = game_library_directory.join("Wind Waker.gcm");

        fs::write(&second_disc_file_path, [0x22; 32]).unwrap();
        fs::write(&first_disc_file_path, [0x11; 32]).unwrap();

        let browse_catalog = load_gc_wii_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert_eq!(browse_catalog.unavailable_reason(), None);
        assert_eq!(browse_catalog.disc_entries().len(), 2);
        assert_eq!(browse_catalog.disc_entries()[0].disc_file_name(), "Resident Evil 4.iso");
        assert_eq!(browse_catalog.disc_entries()[0].disc_file_path(), first_disc_file_path.as_path());
        assert_eq!(browse_catalog.disc_entries()[0].browse_status(), "Optical Disc");
        assert!(
            browse_catalog.disc_entries()[0]
                .browse_hover_details()
                .contains("Resident Evil 4.iso")
        );
        assert_eq!(browse_catalog.disc_entries()[1].disc_file_name(), "Wind Waker.gcm");
        assert_eq!(browse_catalog.disc_entries()[1].disc_file_path(), second_disc_file_path.as_path());
        assert_eq!(browse_catalog.disc_entries()[1].browse_status(), "GameCube");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gc_wii_game_library_browse_catalog_returns_an_empty_catalog_when_the_repo_library_is_missing() {
        let temporary_repository_root = create_repository_layout_without_game_library_directory("browse-catalog-missing-library");
        let nested_working_directory = temporary_repository_root.join("dolrus");

        let browse_catalog = load_gc_wii_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert!(browse_catalog.disc_entries().is_empty());
        assert_eq!(
            browse_catalog.unavailable_reason(),
            Some("The repo `game_library` directory is missing. Create or restore it, then refresh the GC/Wii library.")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn browse_catalog_unavailable_reason_reports_the_repo_root_fallback_message() {
        assert_eq!(
            browse_catalog_unavailable_reason(&DolrusError::new(
                "app-gc-wii-game-library could not find the repo root while resolving while listing repo game-library GC/Wii discs"
            )),
            Some("Launch Dolrus from inside the repository to browse repo GC/Wii discs, or use Pick Disc for a direct image.".to_owned())
        );
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-gc-wii-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }

    fn create_repository_layout_without_game_library_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-gc-wii-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }
}
