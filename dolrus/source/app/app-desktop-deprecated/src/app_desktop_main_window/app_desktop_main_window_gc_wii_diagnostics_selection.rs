use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use crate::AppDesktopGcWiiDiscDiagnosticsOptions;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};
use common_errors::DolrusError;
use serde::{Deserialize, Serialize};

const DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_START: u32 = 0x8000_3200;
const DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_END_EXCLUSIVE: u32 = 0x8000_3210;
pub(super) const DEFAULT_WII_COMMON_KEY_INDEX: u8 = 1;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
    pub(crate) selected_disc_file_path: Option<PathBuf>,
    pub(crate) selected_gamecube_ipl_file_path: Option<PathBuf>,
    pub(crate) maximum_apploader_callback_instruction_count: u64,
    pub(crate) main_dol_instruction_count: u64,
    pub(crate) main_dol_trace_instruction_count: u64,
    pub(crate) main_dol_read_capture_limit: u64,
    pub(crate) main_dol_write_capture_limit: u64,
    pub(crate) main_dol_capture_address_range: Option<(u32, u32)>,
    pub(crate) wii_common_keys: Vec<(u8, [u8; 16])>,
}

impl Default for AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
    fn default() -> Self {
        Self {
            selected_disc_file_path: None,
            selected_gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: 0x100,
            main_dol_instruction_count: 1,
            main_dol_trace_instruction_count: 0,
            main_dol_read_capture_limit: 0,
            main_dol_write_capture_limit: 0,
            main_dol_capture_address_range: None,
            wii_common_keys: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct AppDesktopMainWindowGcWiiDiagnosticsSelection {
    selected_disc_file_path: Option<PathBuf>,
    selected_gamecube_ipl_file_path: Option<PathBuf>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    main_dol_capture_address_range: Option<(u32, u32)>,
    wii_common_keys: Vec<(u8, [u8; 16])>,
}

impl Default for AppDesktopMainWindowGcWiiDiagnosticsSelection {
    fn default() -> Self {
        Self {
            selected_disc_file_path: None,
            selected_gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: 0x100,
            main_dol_instruction_count: 1,
            main_dol_trace_instruction_count: 0,
            main_dol_read_capture_limit: 0,
            main_dol_write_capture_limit: 0,
            main_dol_capture_address_range: None,
            wii_common_keys: Vec::new(),
        }
    }
}

impl AppDesktopMainWindowGcWiiDiagnosticsSelection {
    pub(crate) fn from_persisted_selection(
        working_directory: &Path,
        persisted_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection,
    ) -> Self {
        let mut restored_selection = Self::default();
        let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
        restored_selection.selected_disc_file_path =
            restore_persisted_gc_wii_selection_file_path(persisted_selection.selected_disc_file_path, repository_root.as_deref());
        restored_selection.selected_gamecube_ipl_file_path =
            restore_persisted_gc_wii_selection_file_path(persisted_selection.selected_gamecube_ipl_file_path, repository_root.as_deref());
        restored_selection.maximum_apploader_callback_instruction_count = persisted_selection.maximum_apploader_callback_instruction_count;
        restored_selection.set_main_dol_instruction_count(persisted_selection.main_dol_instruction_count);
        restored_selection.main_dol_trace_instruction_count = persisted_selection.main_dol_trace_instruction_count;
        restored_selection.main_dol_read_capture_limit = persisted_selection.main_dol_read_capture_limit;
        restored_selection.main_dol_write_capture_limit = persisted_selection.main_dol_write_capture_limit;
        if let Some((start_address, end_address_exclusive)) = persisted_selection.main_dol_capture_address_range {
            restored_selection.enable_main_dol_capture_address_range();
            restored_selection.set_main_dol_capture_address_range_start(start_address);
            restored_selection.set_main_dol_capture_address_range_end_exclusive(end_address_exclusive);
        }
        for (common_key_index, common_key_bytes) in persisted_selection.wii_common_keys {
            restored_selection.set_wii_common_key(common_key_index, common_key_bytes);
        }

        restored_selection
    }

    pub(crate) fn to_persisted_selection(&self) -> AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
        AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
            selected_disc_file_path: self.selected_disc_file_path.clone(),
            selected_gamecube_ipl_file_path: self.selected_gamecube_ipl_file_path.clone(),
            maximum_apploader_callback_instruction_count: self.maximum_apploader_callback_instruction_count,
            main_dol_instruction_count: self.main_dol_instruction_count,
            main_dol_trace_instruction_count: self.main_dol_trace_instruction_count,
            main_dol_read_capture_limit: self.main_dol_read_capture_limit,
            main_dol_write_capture_limit: self.main_dol_write_capture_limit,
            main_dol_capture_address_range: self.main_dol_capture_address_range,
            wii_common_keys: self.wii_common_keys.clone(),
        }
    }

    pub(super) fn selected_disc_file_path(&self) -> Option<&Path> {
        self.selected_disc_file_path.as_deref()
    }

    pub(super) fn selected_gamecube_ipl_file_path(&self) -> Option<&Path> {
        self.selected_gamecube_ipl_file_path.as_deref()
    }

    pub(super) fn maximum_apploader_callback_instruction_count(&self) -> u64 {
        self.maximum_apploader_callback_instruction_count
    }

    pub(super) fn main_dol_instruction_count(&self) -> u64 {
        self.main_dol_instruction_count
    }

    pub(super) fn main_dol_trace_instruction_count(&self) -> u64 {
        self.main_dol_trace_instruction_count
    }

    pub(super) fn main_dol_read_capture_limit(&self) -> u64 {
        self.main_dol_read_capture_limit
    }

    pub(super) fn main_dol_write_capture_limit(&self) -> u64 {
        self.main_dol_write_capture_limit
    }

    pub(super) const fn main_dol_capture_address_range(&self) -> Option<(u32, u32)> {
        self.main_dol_capture_address_range
    }

    pub(super) fn wii_common_keys(&self) -> &[(u8, [u8; 16])] {
        &self.wii_common_keys
    }
    pub(super) fn set_selected_disc_file_path(
        &mut self,
        selected_disc_file_path: PathBuf,
    ) {
        self.selected_disc_file_path = Some(selected_disc_file_path);
    }

    pub(super) fn set_selected_gamecube_ipl_file_path(
        &mut self,
        selected_gamecube_ipl_file_path: PathBuf,
    ) {
        self.selected_gamecube_ipl_file_path = Some(selected_gamecube_ipl_file_path);
    }

    pub(super) fn clear_selected_disc_file_path(&mut self) {
        self.selected_disc_file_path = None;
    }

    pub(super) fn clear_selected_gamecube_ipl_file_path(&mut self) {
        self.selected_gamecube_ipl_file_path = None;
    }

    pub(super) fn set_maximum_apploader_callback_instruction_count(
        &mut self,
        maximum_apploader_callback_instruction_count: u64,
    ) -> bool {
        if self.maximum_apploader_callback_instruction_count == maximum_apploader_callback_instruction_count {
            return false;
        }

        self.maximum_apploader_callback_instruction_count = maximum_apploader_callback_instruction_count;
        true
    }

    pub(super) fn set_main_dol_instruction_count(
        &mut self,
        main_dol_instruction_count: u64,
    ) -> bool {
        let main_dol_instruction_count = main_dol_instruction_count.max(1);
        if self.main_dol_instruction_count == main_dol_instruction_count {
            return false;
        }

        self.main_dol_instruction_count = main_dol_instruction_count;
        true
    }

    pub(super) fn set_main_dol_trace_instruction_count(
        &mut self,
        main_dol_trace_instruction_count: u64,
    ) -> bool {
        if self.main_dol_trace_instruction_count == main_dol_trace_instruction_count {
            return false;
        }

        self.main_dol_trace_instruction_count = main_dol_trace_instruction_count;
        true
    }

    pub(super) fn set_main_dol_read_capture_limit(
        &mut self,
        main_dol_read_capture_limit: u64,
    ) -> bool {
        if self.main_dol_read_capture_limit == main_dol_read_capture_limit {
            return false;
        }

        self.main_dol_read_capture_limit = main_dol_read_capture_limit;
        true
    }

    pub(super) fn set_main_dol_write_capture_limit(
        &mut self,
        main_dol_write_capture_limit: u64,
    ) -> bool {
        if self.main_dol_write_capture_limit == main_dol_write_capture_limit {
            return false;
        }

        self.main_dol_write_capture_limit = main_dol_write_capture_limit;
        true
    }

    pub(super) fn enable_main_dol_capture_address_range(&mut self) -> bool {
        if self.main_dol_capture_address_range.is_some() {
            return false;
        }

        self.main_dol_capture_address_range = Some((DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_START, DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_END_EXCLUSIVE));
        true
    }

    pub(super) fn disable_main_dol_capture_address_range(&mut self) -> bool {
        if self.main_dol_capture_address_range.is_none() {
            return false;
        }

        self.main_dol_capture_address_range = None;
        true
    }

    pub(super) fn set_main_dol_capture_address_range_start(
        &mut self,
        start_address: u32,
    ) -> bool {
        let Some((_current_start_address, current_end_address_exclusive)) = self.main_dol_capture_address_range else {
            return false;
        };

        let clamped_start_address = start_address.min(u32::MAX - 1);
        let clamped_end_address_exclusive = current_end_address_exclusive.max(clamped_start_address + 1);
        if self.main_dol_capture_address_range == Some((clamped_start_address, clamped_end_address_exclusive)) {
            return false;
        }

        self.main_dol_capture_address_range = Some((clamped_start_address, clamped_end_address_exclusive));
        true
    }

    pub(super) fn set_main_dol_capture_address_range_end_exclusive(
        &mut self,
        end_address_exclusive: u32,
    ) -> bool {
        let Some((current_start_address, _current_end_address_exclusive)) = self.main_dol_capture_address_range else {
            return false;
        };

        let clamped_end_address_exclusive = end_address_exclusive.max(current_start_address + 1);
        if self.main_dol_capture_address_range == Some((current_start_address, clamped_end_address_exclusive)) {
            return false;
        }

        self.main_dol_capture_address_range = Some((current_start_address, clamped_end_address_exclusive));
        true
    }

    pub(super) fn set_wii_common_key(
        &mut self,
        common_key_index: u8,
        common_key_bytes: [u8; 16],
    ) -> bool {
        match self
            .wii_common_keys
            .iter_mut()
            .find(|(existing_common_key_index, _)| *existing_common_key_index == common_key_index)
        {
            Some((_, existing_common_key_bytes)) if *existing_common_key_bytes == common_key_bytes => false,
            Some((_, existing_common_key_bytes)) => {
                *existing_common_key_bytes = common_key_bytes;
                true
            }
            None => {
                self.wii_common_keys.push((common_key_index, common_key_bytes));
                self.wii_common_keys
                    .sort_by_key(|(existing_common_key_index, _)| *existing_common_key_index);
                true
            }
        }
    }

    pub(super) fn remove_wii_common_key(
        &mut self,
        common_key_index: u8,
    ) -> bool {
        let starting_key_count = self.wii_common_keys.len();
        self.wii_common_keys
            .retain(|(existing_common_key_index, _)| *existing_common_key_index != common_key_index);
        self.wii_common_keys.len() != starting_key_count
    }

    pub(super) fn clear_wii_common_keys(&mut self) -> bool {
        if self.wii_common_keys.is_empty() {
            return false;
        }

        self.wii_common_keys.clear();
        true
    }
    pub(super) fn build_diagnostics_options(&self) -> Option<AppDesktopGcWiiDiscDiagnosticsOptions> {
        self.selected_disc_file_path
            .as_ref()
            .map(|selected_disc_file_path| {
                let mut diagnostics_options = AppDesktopGcWiiDiscDiagnosticsOptions::new(selected_disc_file_path.clone())
                    .with_maximum_apploader_callback_instruction_count(self.maximum_apploader_callback_instruction_count)
                    .with_main_dol_instruction_count(self.main_dol_instruction_count)
                    .with_main_dol_trace_instruction_count(self.main_dol_trace_instruction_count)
                    .with_main_dol_read_capture_limit(self.main_dol_read_capture_limit)
                    .with_main_dol_write_capture_limit(self.main_dol_write_capture_limit);
                if let Some((start_address, end_address_exclusive)) = self.main_dol_capture_address_range {
                    diagnostics_options = diagnostics_options.with_main_dol_capture_address_range(start_address, end_address_exclusive);
                }
                if let Some(selected_gamecube_ipl_file_path) = &self.selected_gamecube_ipl_file_path {
                    diagnostics_options = diagnostics_options.with_gamecube_ipl_file_path(selected_gamecube_ipl_file_path.clone());
                }
                for (common_key_index, common_key_bytes) in &self.wii_common_keys {
                    diagnostics_options = diagnostics_options.with_wii_common_key(*common_key_index, *common_key_bytes);
                }

                diagnostics_options
            })
    }
}

fn restore_persisted_gc_wii_selection_file_path(
    persisted_file_path: Option<PathBuf>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    let persisted_file_path = persisted_file_path?;
    if persisted_file_path.is_file() {
        return Some(persisted_file_path);
    }

    let repository_root = repository_root?;
    recover_gc_wii_selection_file_path_from_repo_suffix(persisted_file_path.as_path(), repository_root)
}

fn recover_gc_wii_selection_file_path_from_repo_suffix(
    persisted_file_path: &Path,
    repository_root: &Path,
) -> Option<PathBuf> {
    let normal_components = persisted_file_path
        .components()
        .filter_map(|component| match component {
            Component::Normal(component_name) => Some(component_name),
            _ => None,
        })
        .collect::<Vec<_>>();

    for suffix_start_index in 0..normal_components.len() {
        let mut relative_candidate_path = PathBuf::new();
        for component_name in &normal_components[suffix_start_index..] {
            relative_candidate_path.push(component_name);
        }

        let recovered_file_path = repository_root.join(relative_candidate_path);
        if recovered_file_path.is_file() {
            return Some(recovered_file_path);
        }
    }

    None
}

pub(super) fn format_gc_wii_capture_limit(capture_limit: u64) -> String {
    if capture_limit == 0 {
        "unlimited".to_owned()
    } else {
        capture_limit.to_string()
    }
}

pub(super) fn format_gc_wii_capture_address_range(main_dol_capture_address_range: Option<(u32, u32)>) -> String {
    match main_dol_capture_address_range {
        Some((start_address, end_address_exclusive)) => format!("[{start_address:#010X}, {end_address_exclusive:#010X})"),
        None => "disabled".to_owned(),
    }
}

pub(super) fn format_gc_wii_common_key_indexes(common_key_indexes: &[u8]) -> String {
    if common_key_indexes.is_empty() {
        return "none".to_owned();
    }

    common_key_indexes
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

pub(super) fn format_gc_wii_common_key_bytes(common_key_bytes: [u8; 16]) -> String {
    let mut formatted_common_key_bytes = String::with_capacity(common_key_bytes.len() * 2);
    for common_key_byte in common_key_bytes {
        let _ = write!(formatted_common_key_bytes, "{common_key_byte:02X}");
    }

    formatted_common_key_bytes
}

pub(super) fn parse_gc_wii_common_key_hex(common_key_hex_text: &str) -> Result<[u8; 16], DolrusError> {
    let sanitized_common_key_hex_text = common_key_hex_text
        .trim()
        .strip_prefix("0x")
        .or_else(|| common_key_hex_text.trim().strip_prefix("0X"))
        .unwrap_or(common_key_hex_text.trim())
        .replace('_', "");
    if sanitized_common_key_hex_text.len() != 32 {
        return Err(DolrusError::new(format!(
            "app-desktop expected exactly 32 hex digits for the Wii common key, but received '{}'",
            common_key_hex_text.trim()
        )));
    }

    let mut common_key_bytes = [0u8; 16];
    for byte_index in 0..common_key_bytes.len() {
        let hex_offset = byte_index * 2;
        common_key_bytes[byte_index] = u8::from_str_radix(&sanitized_common_key_hex_text[hex_offset..hex_offset + 2], 16).map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not parse the Wii common key bytes '{}': {error}",
                common_key_hex_text.trim()
            ))
        })?;
    }

    Ok(common_key_bytes)
}
#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        AppDesktopMainWindowGcWiiDiagnosticsSelection, AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection, format_gc_wii_common_key_bytes,
        parse_gc_wii_common_key_hex,
    };

    #[test]
    fn build_diagnostics_options_include_current_selection_controls() {
        let mut diagnostics_selection = AppDesktopMainWindowGcWiiDiagnosticsSelection::default();
        diagnostics_selection.set_selected_disc_file_path("C:/roms/Mario Galaxy.iso".into());
        diagnostics_selection.set_selected_gamecube_ipl_file_path("C:/roms/gc-ipl.bin".into());
        diagnostics_selection.set_maximum_apploader_callback_instruction_count(144);
        diagnostics_selection.set_main_dol_instruction_count(27);
        diagnostics_selection.set_main_dol_trace_instruction_count(5);
        diagnostics_selection.set_main_dol_read_capture_limit(9);
        diagnostics_selection.set_main_dol_write_capture_limit(7);
        diagnostics_selection.enable_main_dol_capture_address_range();
        diagnostics_selection.set_main_dol_capture_address_range_start(0x8000_3204);
        diagnostics_selection.set_main_dol_capture_address_range_end_exclusive(0x8000_3214);
        diagnostics_selection.set_wii_common_key(1, [0x42; 16]);
        diagnostics_selection.set_wii_common_key(0, [0x11; 16]);

        let diagnostics_options = diagnostics_selection.build_diagnostics_options().unwrap();

        assert_eq!(diagnostics_options.disc_file_path(), Path::new("C:/roms/Mario Galaxy.iso"));
        assert_eq!(diagnostics_options.gamecube_ipl_file_path(), Some(Path::new("C:/roms/gc-ipl.bin")));
        assert_eq!(diagnostics_options.maximum_apploader_callback_instruction_count(), 144);
        assert_eq!(diagnostics_options.main_dol_instruction_count(), 27);
        assert_eq!(diagnostics_options.main_dol_trace_instruction_count(), 5);
        assert_eq!(diagnostics_options.main_dol_read_capture_limit(), 9);
        assert_eq!(diagnostics_options.main_dol_write_capture_limit(), 7);
        assert_eq!(diagnostics_options.main_dol_capture_address_range(), Some((0x8000_3204, 0x8000_3214)));
        assert_eq!(diagnostics_options.wii_common_keys(), &[(0, [0x11; 16]), (1, [0x42; 16])]);
    }

    #[test]
    fn main_dol_instruction_budget_is_clamped_to_one() {
        let mut diagnostics_selection = AppDesktopMainWindowGcWiiDiagnosticsSelection::default();

        diagnostics_selection.set_main_dol_instruction_count(0);

        assert_eq!(diagnostics_selection.main_dol_instruction_count(), 1);
    }

    #[test]
    fn main_dol_capture_address_range_stays_non_empty_when_the_start_moves_forward() {
        let mut diagnostics_selection = AppDesktopMainWindowGcWiiDiagnosticsSelection::default();
        diagnostics_selection.enable_main_dol_capture_address_range();

        diagnostics_selection.set_main_dol_capture_address_range_start(0x8000_3210);

        assert_eq!(diagnostics_selection.main_dol_capture_address_range(), Some((0x8000_3210, 0x8000_3211)));
    }

    #[test]
    fn set_wii_common_key_replaces_existing_entries_by_index() {
        let mut diagnostics_selection = AppDesktopMainWindowGcWiiDiagnosticsSelection::default();

        diagnostics_selection.set_wii_common_key(1, [0x42; 16]);
        diagnostics_selection.set_wii_common_key(1, [0x43; 16]);

        assert_eq!(diagnostics_selection.wii_common_keys(), &[(1, [0x43; 16])]);
    }

    #[test]
    fn parse_gc_wii_common_key_hex_accepts_optional_prefixes_and_separators() {
        let common_key_bytes = parse_gc_wii_common_key_hex("0x4242_4242_4242_4242_4242_4242_4242_4242").unwrap();

        assert_eq!(common_key_bytes, [0x42; 16]);
        assert_eq!(format_gc_wii_common_key_bytes(common_key_bytes), "42424242424242424242424242424242");
    }

    #[test]
    fn persisted_selection_round_trips_the_current_gc_wii_controls() {
        let temporary_directory = create_temporary_directory("gc-wii-selection-round-trip");
        let disc_file_path = temporary_directory.join("Mario Galaxy.iso");
        let gamecube_ipl_file_path = temporary_directory.join("gc-ipl.bin");
        let mut diagnostics_selection = AppDesktopMainWindowGcWiiDiagnosticsSelection::default();
        fs::write(&disc_file_path, [0x00; 32]).unwrap();
        fs::write(&gamecube_ipl_file_path, [0x11; 32]).unwrap();
        diagnostics_selection.set_selected_disc_file_path(disc_file_path.into());
        diagnostics_selection.set_selected_gamecube_ipl_file_path(gamecube_ipl_file_path.into());
        diagnostics_selection.set_maximum_apploader_callback_instruction_count(144);
        diagnostics_selection.set_main_dol_instruction_count(27);
        diagnostics_selection.set_main_dol_trace_instruction_count(5);
        diagnostics_selection.set_main_dol_read_capture_limit(9);
        diagnostics_selection.set_main_dol_write_capture_limit(7);
        diagnostics_selection.enable_main_dol_capture_address_range();
        diagnostics_selection.set_main_dol_capture_address_range_start(0x8000_3204);
        diagnostics_selection.set_main_dol_capture_address_range_end_exclusive(0x8000_3214);
        diagnostics_selection.set_wii_common_key(1, [0x42; 16]);
        diagnostics_selection.set_wii_common_key(0, [0x11; 16]);

        let restored_selection =
            AppDesktopMainWindowGcWiiDiagnosticsSelection::from_persisted_selection(&temporary_directory, diagnostics_selection.to_persisted_selection());

        assert_eq!(restored_selection, diagnostics_selection);

        fs::remove_dir_all(temporary_directory).unwrap();
    }

    #[test]
    fn persisted_selection_recovers_stale_disc_and_ipl_paths_from_the_current_repo_root() {
        let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-recover");
        let working_directory = temporary_repository_root.join("dolrus");
        let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
        let recovered_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");

        fs::create_dir_all(recovered_disc_file_path.parent().unwrap()).unwrap();
        fs::create_dir_all(recovered_ipl_file_path.parent().unwrap()).unwrap();
        fs::write(&recovered_disc_file_path, [0x00; 32]).unwrap();
        fs::write(&recovered_ipl_file_path, [0x11; 32]).unwrap();

        let restored_selection = AppDesktopMainWindowGcWiiDiagnosticsSelection::from_persisted_selection(
            &working_directory,
            AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(PathBuf::from("X:/old-root/discs/Mario Galaxy.iso")),
                selected_gamecube_ipl_file_path: Some(PathBuf::from("X:/old-root/bios/gc-ipl.bin")),
                maximum_apploader_callback_instruction_count: 144,
                main_dol_instruction_count: 27,
                main_dol_trace_instruction_count: 5,
                main_dol_read_capture_limit: 9,
                main_dol_write_capture_limit: 7,
                main_dol_capture_address_range: Some((0x8000_3204, 0x8000_3214)),
                wii_common_keys: vec![(1, [0x42; 16])],
            },
        );

        assert_eq!(restored_selection.selected_disc_file_path(), Some(recovered_disc_file_path.as_path()));
        assert_eq!(restored_selection.selected_gamecube_ipl_file_path(), Some(recovered_ipl_file_path.as_path()));
        assert_eq!(restored_selection.maximum_apploader_callback_instruction_count(), 144);
        assert_eq!(restored_selection.main_dol_instruction_count(), 27);
        assert_eq!(restored_selection.main_dol_trace_instruction_count(), 5);
        assert_eq!(restored_selection.main_dol_capture_address_range(), Some((0x8000_3204, 0x8000_3214)));
        assert_eq!(restored_selection.wii_common_keys(), &[(1, [0x42; 16])]);

        fs::remove_dir_all(temporary_repository_root).unwrap();
    }

    #[test]
    fn persisted_selection_drops_missing_disc_and_ipl_paths() {
        let temporary_directory = create_temporary_directory("gc-wii-selection-restore");
        let missing_disc_file_path = temporary_directory.join("Missing.iso");
        let missing_ipl_file_path = temporary_directory.join("missing-ipl.bin");

        let restored_selection = AppDesktopMainWindowGcWiiDiagnosticsSelection::from_persisted_selection(
            &temporary_directory,
            AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(missing_disc_file_path),
                selected_gamecube_ipl_file_path: Some(missing_ipl_file_path),
                maximum_apploader_callback_instruction_count: 144,
                main_dol_instruction_count: 27,
                main_dol_trace_instruction_count: 5,
                main_dol_read_capture_limit: 9,
                main_dol_write_capture_limit: 7,
                main_dol_capture_address_range: Some((0x8000_3204, 0x8000_3214)),
                wii_common_keys: vec![(1, [0x42; 16])],
            },
        );

        assert_eq!(restored_selection.selected_disc_file_path(), None);
        assert_eq!(restored_selection.selected_gamecube_ipl_file_path(), None);
        assert_eq!(restored_selection.maximum_apploader_callback_instruction_count(), 144);
        assert_eq!(restored_selection.main_dol_instruction_count(), 27);
        assert_eq!(restored_selection.main_dol_trace_instruction_count(), 5);
        assert_eq!(restored_selection.main_dol_capture_address_range(), Some((0x8000_3204, 0x8000_3214)));
        assert_eq!(restored_selection.wii_common_keys(), &[(1, [0x42; 16])]);

        fs::remove_dir_all(temporary_directory).unwrap();
    }

    fn create_temporary_directory(test_name: &str) -> std::path::PathBuf {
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

    fn create_temporary_repository_layout(test_name: &str) -> std::path::PathBuf {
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
}
