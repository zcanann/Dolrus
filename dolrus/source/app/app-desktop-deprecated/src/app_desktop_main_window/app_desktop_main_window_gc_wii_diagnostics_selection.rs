use std::path::{Path, PathBuf};

use crate::AppDesktopGcWiiDiscDiagnosticsOptions;

const DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_START: u32 = 0x8000_3200;
const DEFAULT_MAIN_DOL_CAPTURE_ADDRESS_END_EXCLUSIVE: u32 = 0x8000_3210;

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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::AppDesktopMainWindowGcWiiDiagnosticsSelection;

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

        let diagnostics_options = diagnostics_selection.build_diagnostics_options().unwrap();

        assert_eq!(diagnostics_options.disc_file_path(), Path::new("C:/roms/Mario Galaxy.iso"));
        assert_eq!(diagnostics_options.gamecube_ipl_file_path(), Some(Path::new("C:/roms/gc-ipl.bin")));
        assert_eq!(diagnostics_options.maximum_apploader_callback_instruction_count(), 144);
        assert_eq!(diagnostics_options.main_dol_instruction_count(), 27);
        assert_eq!(diagnostics_options.main_dol_trace_instruction_count(), 5);
        assert_eq!(diagnostics_options.main_dol_read_capture_limit(), 9);
        assert_eq!(diagnostics_options.main_dol_write_capture_limit(), 7);
        assert_eq!(diagnostics_options.main_dol_capture_address_range(), Some((0x8000_3204, 0x8000_3214)));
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
}
