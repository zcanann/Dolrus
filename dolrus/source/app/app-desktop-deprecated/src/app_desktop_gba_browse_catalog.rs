use std::path::{Path, PathBuf};

use app_gba_game_library::{
    GbaGameLibraryRomEntry, GbaGameLibraryRomInspection, list_game_library_gba_rom_entries, list_game_library_gba_rom_entries_without_inspection,
};
use common_errors::DolrusError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGbaBrowseCatalog {
    pub(crate) rom_entries: Vec<AppDesktopGbaBrowseEntry>,
    pub(crate) unavailable_reason: Option<String>,
}

impl AppDesktopGbaBrowseCatalog {
    pub fn rom_entries(&self) -> &[AppDesktopGbaBrowseEntry] {
        &self.rom_entries
    }

    pub fn unavailable_reason(&self) -> Option<&str> {
        self.unavailable_reason.as_deref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGbaBrowseEntry {
    pub(crate) cartridge_rom_file_name: String,
    pub(crate) cartridge_rom_query: String,
    pub(crate) cartridge_rom_file_path: PathBuf,
    pub(crate) cartridge_save_file_path: PathBuf,
    pub(crate) cartridge_save_file_exists: bool,
    pub(crate) inspection: Option<GbaGameLibraryRomInspection>,
    pub(crate) inspection_error_message: Option<String>,
}

impl AppDesktopGbaBrowseEntry {
    pub fn cartridge_rom_file_name(&self) -> &str {
        &self.cartridge_rom_file_name
    }

    pub fn cartridge_rom_query(&self) -> &str {
        &self.cartridge_rom_query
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

    pub fn inspection(&self) -> Option<&GbaGameLibraryRomInspection> {
        self.inspection.as_ref()
    }

    pub fn inspection_error_message(&self) -> Option<&str> {
        self.inspection_error_message.as_deref()
    }

    pub fn browse_title(&self) -> &str {
        if self.cartridge_rom_query.contains('/') {
            self.cartridge_rom_query()
        } else {
            self.cartridge_rom_file_name()
        }
    }

    pub fn browse_subtitle(&self) -> String {
        match self.inspection() {
            Some(inspection) => format!(
                "Header {} | code {} | maker {}",
                inspection.header_title(),
                inspection.game_code(),
                inspection.maker_code()
            ),
            None => self
                .cartridge_rom_file_path()
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .display()
                .to_string(),
        }
    }

    pub fn browse_status(&self) -> String {
        let save_file_status = if self.cartridge_save_file_exists() { "Save present" } else { "Save missing" };

        match (self.inspection(), self.inspection_error_message()) {
            (Some(inspection), _) => format!(
                "{} | {}",
                inspection
                    .provisioned_save_type()
                    .or(inspection.detected_save_type())
                    .unwrap_or("No save"),
                save_file_status
            ),
            (None, Some(_)) => format!("Inspect failed | {save_file_status}"),
            (None, None) => format!("Metadata deferred | {save_file_status}"),
        }
    }

    pub fn browse_hover_details(&self) -> String {
        let mut lines = vec![
            format!("ROM: {}", self.cartridge_rom_file_path().display()),
            format!(
                "Save: {} ({})",
                self.cartridge_save_file_path().display(),
                if self.cartridge_save_file_exists() { "present" } else { "missing" }
            ),
        ];

        if let Some(inspection) = self.inspection() {
            lines.push(format!("Header title: {}", inspection.header_title()));
            lines.push(format!("Game code: {}", inspection.game_code()));
            lines.push(format!("Maker code: {}", inspection.maker_code()));
            lines.push(format!(
                "Header checksum: {}",
                if inspection.header_checksum_valid() { "valid" } else { "invalid" }
            ));
            lines.push(format!(
                "ROM size: pristine={} visible={}",
                inspection.pristine_rom_byte_count(),
                inspection.visible_rom_byte_count()
            ));
            lines.push(format!(
                "Save type: detected={} provisioned={}",
                inspection.detected_save_type().unwrap_or("none"),
                inspection.provisioned_save_type().unwrap_or("none")
            ));
            lines.push(format!(
                "Hardware: rtc-detected={} rtc-provisioned={} e-reader={} light={} gyro={} rumble={} tilt={}",
                format_toggle(inspection.detected_rtc_backed_gpio()),
                format_toggle(inspection.provisioned_rtc_backed_gpio()),
                format_toggle(inspection.provisioned_e_reader()),
                format_toggle(inspection.provisioned_light_sensor()),
                format_toggle(inspection.provisioned_gyro_sensor()),
                format_toggle(inspection.provisioned_rumble()),
                format_toggle(inspection.provisioned_tilt_sensor()),
            ));
            lines.push(format!(
                "Required hardware: {}",
                format_string_list_or_none(inspection.required_hardware_features())
            ));
        } else if let Some(inspection_error_message) = self.inspection_error_message() {
            lines.push(format!("Inspection: failed: {inspection_error_message}"));
        } else {
            lines.push("Inspection: deferred until an explicit metadata load path exists.".to_owned());
        }

        lines.join("\n")
    }
}

pub fn load_gba_game_library_browse_catalog(working_directory: &Path) -> Result<AppDesktopGbaBrowseCatalog, DolrusError> {
    load_gba_game_library_browse_catalog_with_loader(working_directory, list_game_library_gba_rom_entries_without_inspection)
}

pub fn load_gba_game_library_browse_catalog_with_inspection(working_directory: &Path) -> Result<AppDesktopGbaBrowseCatalog, DolrusError> {
    load_gba_game_library_browse_catalog_with_loader(working_directory, list_game_library_gba_rom_entries)
}

fn load_gba_game_library_browse_catalog_with_loader<RomEntryLoader>(
    working_directory: &Path,
    rom_entry_loader: RomEntryLoader,
) -> Result<AppDesktopGbaBrowseCatalog, DolrusError>
where
    RomEntryLoader: FnOnce(&Path) -> Result<Vec<GbaGameLibraryRomEntry>, DolrusError>,
{
    let (rom_entries, unavailable_reason) = match rom_entry_loader(working_directory) {
        Ok(rom_entries) => (rom_entries, None),
        Err(error) if browse_catalog_unavailable_reason(&error).is_some() => {
            let unavailable_reason = browse_catalog_unavailable_reason(&error);
            log::warn!(
                "app-desktop is opening with an empty repo GBA browse catalog because the repo library is currently unavailable from '{}': {}",
                working_directory.display(),
                error
            );
            (Vec::new(), unavailable_reason)
        }
        Err(error) => return Err(error),
    };

    Ok(build_browse_catalog_from_rom_entries(rom_entries, unavailable_reason))
}

fn build_browse_catalog_from_rom_entries(
    rom_entries: Vec<GbaGameLibraryRomEntry>,
    unavailable_reason: Option<String>,
) -> AppDesktopGbaBrowseCatalog {
    let rom_entries = rom_entries
        .into_iter()
        .map(|rom_entry| AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: rom_entry.cartridge_rom_file_name,
            cartridge_rom_query: rom_entry.cartridge_rom_query,
            cartridge_rom_file_path: rom_entry.cartridge_rom_file_path,
            cartridge_save_file_path: rom_entry.cartridge_save_file_path,
            cartridge_save_file_exists: rom_entry.cartridge_save_file_exists,
            inspection: rom_entry.inspection,
            inspection_error_message: rom_entry.inspection_error_message,
        })
        .collect();

    AppDesktopGbaBrowseCatalog {
        rom_entries,
        unavailable_reason,
    }
}

fn browse_catalog_unavailable_reason(error: &DolrusError) -> Option<String> {
    let error_message = error.message();

    if error_message.starts_with("app-gba-game-library could not find the repo root while resolving while listing repo game-library GBA ROMs") {
        return Some("Launch Dolrus from inside the repository to browse repo GBA ROMs, or use Pick ROM Files for direct opens.".to_owned());
    }

    if error_message.starts_with("app-gba-game-library could not find the repo game-library GBA directory at '") {
        return Some("The repo `game_library/gba` directory is missing. Create or restore it, then refresh the library.".to_owned());
    }

    None
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_errors::DolrusError;

    use super::{browse_catalog_unavailable_reason, load_gba_game_library_browse_catalog, load_gba_game_library_browse_catalog_with_inspection};

    #[test]
    fn load_gba_game_library_browse_catalog_returns_repo_entries_with_save_metadata() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");
        let second_save_file_path = gba_game_library_directory.join("Metroid Fusion.sav");

        fs::write(&first_rom_file_path, build_test_gba_rom_bytes()).unwrap();
        fs::write(&second_rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();
        fs::write(&second_save_file_path, [0x5A; 16]).unwrap();

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert_eq!(browse_catalog.rom_entries().len(), 2);
        assert_eq!(browse_catalog.unavailable_reason(), None);
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_file_name(), "Golden Sun.gba");
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_query(), "Golden Sun.gba");
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_file_path(), first_rom_file_path.as_path());
        assert_eq!(
            browse_catalog.rom_entries()[0].cartridge_save_file_path(),
            gba_game_library_directory.join("Golden Sun.sav").as_path()
        );
        assert!(!browse_catalog.rom_entries()[0].cartridge_save_file_exists());
        assert_eq!(browse_catalog.rom_entries()[0].inspection().is_none(), true);
        assert_eq!(browse_catalog.rom_entries()[0].browse_status(), "Metadata deferred | Save missing");
        assert!(
            browse_catalog.rom_entries()[0]
                .browse_hover_details()
                .contains("Inspection: deferred until an explicit metadata load path exists.")
        );
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_file_name(), "Metroid Fusion.gba");
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_query(), "Metroid Fusion.gba");
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_file_path(), second_rom_file_path.as_path());
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_save_file_path(), second_save_file_path.as_path());
        assert!(browse_catalog.rom_entries()[1].cartridge_save_file_exists());
        assert_eq!(browse_catalog.rom_entries()[1].browse_status(), "Metadata deferred | Save present");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gba_game_library_browse_catalog_defers_inspection_during_startup() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog-inspection-failure");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Broken.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert_eq!(browse_catalog.rom_entries().len(), 1);
        assert_eq!(browse_catalog.unavailable_reason(), None);
        assert!(browse_catalog.rom_entries()[0].inspection().is_none());
        assert_eq!(browse_catalog.rom_entries()[0].browse_status(), "Metadata deferred | Save missing");
        assert!(
            browse_catalog.rom_entries()[0]
                .browse_hover_details()
                .contains("Inspection: deferred until an explicit metadata load path exists.")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gba_game_library_browse_catalog_preserves_repo_relative_queries_for_nested_entries() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog-nested-query");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let nested_rom_directory = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("RPG")
            .join("Camelot");
        let nested_rom_file_path = nested_rom_directory.join("Golden Sun.gba");

        fs::create_dir_all(&nested_rom_directory).unwrap();
        fs::write(&nested_rom_file_path, build_test_gba_rom_bytes()).unwrap();

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert_eq!(browse_catalog.rom_entries().len(), 1);
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_query(), "RPG/Camelot/Golden Sun.gba");
        assert_eq!(browse_catalog.rom_entries()[0].browse_title(), "RPG/Camelot/Golden Sun.gba");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gba_game_library_browse_catalog_returns_supported_non_gba_repo_entries() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog-supported-extensions");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let agb_rom_file_path = gba_game_library_directory.join("Boktai.agb");
        let agb_save_file_path = gba_game_library_directory.join("Boktai.sav");
        let bin_rom_file_path = gba_game_library_directory.join("WarioWare.bin");

        fs::write(&agb_rom_file_path, build_test_gba_rom_bytes()).unwrap();
        fs::write(&agb_save_file_path, [0xA5; 16]).unwrap();
        fs::write(&bin_rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert_eq!(browse_catalog.rom_entries().len(), 2);
        assert_eq!(browse_catalog.unavailable_reason(), None);
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_file_name(), "Boktai.agb");
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_query(), "Boktai.agb");
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_file_path(), agb_rom_file_path.as_path());
        assert_eq!(browse_catalog.rom_entries()[0].cartridge_save_file_path(), agb_save_file_path.as_path());
        assert!(browse_catalog.rom_entries()[0].cartridge_save_file_exists());
        assert_eq!(browse_catalog.rom_entries()[0].browse_title(), "Boktai.agb");
        assert_eq!(browse_catalog.rom_entries()[0].browse_status(), "Metadata deferred | Save present");
        assert!(
            browse_catalog.rom_entries()[0]
                .browse_hover_details()
                .contains("Save: ")
        );
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_file_name(), "WarioWare.bin");
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_query(), "WarioWare.bin");
        assert_eq!(browse_catalog.rom_entries()[1].cartridge_rom_file_path(), bin_rom_file_path.as_path());
        assert_eq!(
            browse_catalog.rom_entries()[1].cartridge_save_file_path(),
            gba_game_library_directory.join("WarioWare.sav").as_path()
        );
        assert!(!browse_catalog.rom_entries()[1].cartridge_save_file_exists());
        assert_eq!(browse_catalog.rom_entries()[1].browse_title(), "WarioWare.bin");
        assert_eq!(browse_catalog.rom_entries()[1].browse_status(), "Metadata deferred | Save missing");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gba_game_library_browse_catalog_with_inspection_populates_repo_metadata_after_deferred_startup() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog-inspected");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");
        let save_file_path = gba_game_library_directory.join("Metroid Fusion.sav");

        fs::write(&rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();
        fs::write(&save_file_path, [0x5A; 16]).unwrap();

        let browse_catalog = load_gba_game_library_browse_catalog_with_inspection(&nested_working_directory).unwrap();

        assert_eq!(browse_catalog.rom_entries().len(), 1);
        assert_eq!(browse_catalog.rom_entries()[0].browse_status(), "Flash1M | Save present");
        assert_eq!(browse_catalog.rom_entries()[0].browse_subtitle(), "Header TEST GAME | code ABCE | maker 01");
        assert!(
            browse_catalog.rom_entries()[0]
                .browse_hover_details()
                .contains("Required hardware: none")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gba_game_library_browse_catalog_returns_an_empty_catalog_when_the_repo_gba_directory_is_missing() {
        let temporary_repository_root = create_repository_layout_without_gba_directory("browse-catalog-missing-gba-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus");

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert!(browse_catalog.rom_entries().is_empty());
        assert_eq!(
            browse_catalog.unavailable_reason(),
            Some("The repo `game_library/gba` directory is missing. Create or restore it, then refresh the library.")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn browse_catalog_unavailable_reason_reports_the_repo_root_fallback_message() {
        assert_eq!(
            browse_catalog_unavailable_reason(&DolrusError::new(
                "app-gba-game-library could not find the repo root while resolving while listing repo game-library GBA ROMs"
            )),
            Some("Launch Dolrus from inside the repository to browse repo GBA ROMs, or use Pick ROM Files for direct opens.".to_owned())
        );
    }

    #[test]
    fn load_gba_game_library_browse_catalog_keeps_an_available_empty_repo_library_distinct_from_unavailable_fallbacks() {
        let temporary_repository_root = create_temporary_repository_layout("browse-catalog-empty-library");
        let nested_working_directory = temporary_repository_root.join("dolrus");

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        assert!(browse_catalog.rom_entries().is_empty());
        assert_eq!(browse_catalog.unavailable_reason(), None);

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

    fn create_repository_layout_without_gba_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library")).unwrap();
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

    fn build_test_gba_rom_bytes() -> Vec<u8> {
        build_test_gba_rom_bytes_with_save_signature(b"")
    }

    fn build_test_gba_rom_bytes_with_save_signature(save_signature: &[u8]) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; 0x0002_0000];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
        if !save_signature.is_empty() {
            rom_bytes[0x0100..0x0100 + save_signature.len()].copy_from_slice(save_signature);
        }

        rom_bytes
    }

    fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

        0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
    }
}

fn format_toggle(enabled: bool) -> &'static str {
    if enabled { "yes" } else { "no" }
}

fn format_string_list_or_none(values: &[String]) -> String {
    if values.is_empty() { "none".to_owned() } else { values.join(", ") }
}
