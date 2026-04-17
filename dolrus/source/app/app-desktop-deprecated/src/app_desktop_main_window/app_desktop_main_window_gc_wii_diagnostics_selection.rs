use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::AppDesktopGcWiiDiscDiagnosticsOptions;
use common_errors::DolrusError;

const DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_START: u32 = 0x8000_3200;
const DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_END_EXCLUSIVE: u32 = 0x8000_3210;
pub(super) const DEFAULT_WII_COMMON_KEY_INDEX: u8 = 1;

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
    use std::path::Path;

    use super::{AppDesktopMainWindowGcWiiDiagnosticsSelection, format_gc_wii_common_key_bytes, parse_gc_wii_common_key_hex};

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
}
