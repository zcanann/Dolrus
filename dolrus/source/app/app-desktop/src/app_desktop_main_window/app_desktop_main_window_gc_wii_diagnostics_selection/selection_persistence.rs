use std::path::Path;

use super::selection_data::{AppDesktopMainWindowGcWiiDiagnosticsSelection, AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection};
use crate::app_desktop_gc_wii_path_recovery::restore_gc_wii_file_path;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

impl AppDesktopMainWindowGcWiiDiagnosticsSelection {
    pub(crate) fn from_persisted_selection(
        working_directory: &Path,
        persisted_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection,
    ) -> Self {
        let mut restored_selection = Self::default();
        let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
        restored_selection.selected_disc_file_path = restore_gc_wii_file_path(persisted_selection.selected_disc_file_path, repository_root.as_deref());
        restored_selection.selected_gamecube_ipl_file_path =
            restore_gc_wii_file_path(persisted_selection.selected_gamecube_ipl_file_path, repository_root.as_deref());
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
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::super::test_support::{create_temporary_directory, create_temporary_repository_layout};
    use super::{AppDesktopMainWindowGcWiiDiagnosticsSelection, AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection};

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
}
