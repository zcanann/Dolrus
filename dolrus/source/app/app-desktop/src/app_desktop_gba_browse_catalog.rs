use std::path::{Path, PathBuf};

use app_gba_game_library::list_game_library_gba_rom_entries;
use common_errors::DolrusError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGbaBrowseCatalog {
    pub(crate) rom_entries: Vec<AppDesktopGbaBrowseEntry>,
}

impl AppDesktopGbaBrowseCatalog {
    pub fn rom_entries(&self) -> &[AppDesktopGbaBrowseEntry] {
        &self.rom_entries
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGbaBrowseEntry {
    pub(crate) cartridge_rom_file_name: String,
    pub(crate) cartridge_rom_file_path: PathBuf,
    pub(crate) cartridge_save_file_path: PathBuf,
    pub(crate) cartridge_save_file_exists: bool,
}

impl AppDesktopGbaBrowseEntry {
    pub fn cartridge_rom_file_name(&self) -> &str {
        &self.cartridge_rom_file_name
    }

    pub fn cartridge_rom_file_path(&self) -> &Path {
        &self.cartridge_rom_file_path
    }

    pub fn cartridge_save_file_path(&self) -> &Path {
        &self.cartridge_save_file_path
    }

    pub const fn cartridge_save_file_exists(&self) -> bool {
        self.cartridge_save_file_exists
    }
}

pub fn load_gba_game_library_browse_catalog(working_directory: &Path) -> Result<AppDesktopGbaBrowseCatalog, DolrusError> {
    let rom_entries = list_game_library_gba_rom_entries(working_directory)?
        .into_iter()
        .map(|rom_entry| AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: rom_entry.cartridge_rom_file_name,
            cartridge_rom_file_path: rom_entry.cartridge_rom_file_path,
            cartridge_save_file_path: rom_entry.cartridge_save_file_path,
            cartridge_save_file_exists: rom_entry.cartridge_save_file_exists,
        })
        .collect();

    Ok(AppDesktopGbaBrowseCatalog { rom_entries })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::load_gba_game_library_browse_catalog;

    #[test]
    fn load_gba_game_library_browse_catalog_returns_repo_entries_with_save_metadata() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");
        let second_save_file_path = gba_game_library_directory.join("Metroid Fusion.sav");

        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_save_file_path, [0x5A; 16]).unwrap();

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert_eq!(browse_catalog.rom_entries().len(), 2);
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_file_name(), "Golden Sun.gba");
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_file_path(), first_rom_file_path.as_path());
        assert_eq!(
            browse_catalog.rom_entries()[0].cartridge_save_file_path(),
            gba_game_library_directory.join("Golden Sun.sav").as_path()
        );
        assert!(!browse_catalog.rom_entries()[0].cartridge_save_file_exists());
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_file_name(), "Metroid Fusion.gba");
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_file_path(), second_rom_file_path.as_path());
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_save_file_path(), second_save_file_path.as_path());
        assert!(browse_catalog.rom_entries()[1].cartridge_save_file_exists());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
        fs::write(
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            [0u8; 16],
        )
        .unwrap();

        temporary_repository_root
    }
}
