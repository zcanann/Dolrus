use eframe::egui::{self, RichText};

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use super::app_desktop_main_window_workspace_widgets::{draw_workspace_action_button, draw_workspace_list_row, show_workspace_section_header};

impl AppDesktopMainWindowState {
    pub(crate) fn show_game_library_contents(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        let background_task_in_progress = self.background_task_in_progress();
        let browse_catalog_metadata_enrichment_in_progress = self.browse_catalog_metadata_enrichment_in_progress();
        let workspace_theme = AppDesktopWorkspaceTheme::default();

        self.show_game_library_action_bar(user_interface, background_task_in_progress, browse_catalog_metadata_enrichment_in_progress);
        if browse_catalog_metadata_enrichment_in_progress {
            user_interface.add_space(8.0);
            user_interface.label(
                RichText::new("Repo metadata is loading in the background. Launching remains available while details populate.")
                    .color(workspace_theme.foreground_preview),
            );
        }
        user_interface.add_space(8.0);
        self.show_repo_gba_rom_browser(user_interface, workspace_theme);
    }

    fn show_game_library_action_bar(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        browse_catalog_metadata_enrichment_in_progress: bool,
    ) {
        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(user_interface, "Pick ROM Files", !background_task_in_progress, true).clicked() {
                self.pick_direct_rom_file_selection();
            }

            if draw_workspace_action_button(
                user_interface,
                "Refresh Repo ROMs",
                !background_task_in_progress && !browse_catalog_metadata_enrichment_in_progress,
                false,
            )
            .clicked()
            {
                self.refresh_browse_catalog_or_record_error();
            }

            if draw_workspace_action_button(
                user_interface,
                "Select All",
                gba_game_library_can_select_all(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.select_all_repo_roms();
            }

            if draw_workspace_action_button(
                user_interface,
                "Clear Selection",
                gba_game_library_can_clear_selection(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.clear_selected_repo_roms();
            }

            if draw_workspace_action_button(
                user_interface,
                "Launch Selection",
                gba_game_library_can_launch_selection(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.launch_selected_repo_roms();
            }
        });
    }

    fn show_repo_gba_rom_browser(
        &mut self,
        user_interface: &mut egui::Ui,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        show_workspace_section_header(
            user_interface,
            "Repo GBA ROMs",
            "Choose one or more repo ROMs to stage or launch directly from the docked desktop workspace.",
        );
        user_interface.add_space(8.0);

        if self.browse_catalog.rom_entries().is_empty() {
            for empty_state_line in self.game_library_empty_state_lines() {
                user_interface.label(RichText::new(empty_state_line).color(workspace_theme.foreground_preview));
            }
            return;
        }

        let browse_entries = self.browse_catalog.rom_entries().to_vec();
        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            user_interface.spacing_mut().item_spacing.y = 4.0;

            for browse_entry in browse_entries {
                let rom_file_path = browse_entry.cartridge_rom_file_path().to_path_buf();
                let selected = self.selected_repo_rom_file_paths.contains(&rom_file_path);
                if draw_workspace_list_row(
                    user_interface,
                    browse_entry.browse_title(),
                    &browse_entry.browse_subtitle(),
                    &browse_entry.browse_status(),
                    selected,
                    browse_entry.cartridge_save_file_exists(),
                )
                .on_hover_text(browse_entry.browse_hover_details())
                .clicked()
                {
                    if selected {
                        self.remove_selected_repo_rom_file_path(&rom_file_path);
                    } else {
                        self.add_selected_repo_rom_file_path(&rom_file_path);
                    }
                }
            }
        });
    }
}

fn gba_game_library_can_select_all(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress
        && !main_window_state.browse_catalog.rom_entries().is_empty()
        && main_window_state.selected_repo_rom_file_paths.len() < main_window_state.browse_catalog.rom_entries().len()
}

fn gba_game_library_can_clear_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && !main_window_state.selected_repo_rom_file_paths.is_empty()
}

fn gba_game_library_can_launch_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && !main_window_state.selected_repo_rom_file_paths.is_empty()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use super::{gba_game_library_can_clear_selection, gba_game_library_can_launch_selection, gba_game_library_can_select_all};
    use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry};

    #[test]
    fn gba_game_library_can_select_all_requires_remaining_repo_entries() {
        let temporary_repository_root = create_temporary_repository_layout("gba-browser-select-all");
        let working_directory = temporary_repository_root.join("dolrus");
        let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());

        assert!(gba_game_library_can_select_all(&main_window_state, false));

        main_window_state.select_all_repo_roms();

        assert!(!gba_game_library_can_select_all(&main_window_state, false));
        assert!(!gba_game_library_can_select_all(&main_window_state, true));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn gba_game_library_can_clear_selection_requires_existing_selection() {
        let temporary_repository_root = create_temporary_repository_layout("gba-browser-clear-selection");
        let working_directory = temporary_repository_root.join("dolrus");
        let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());

        assert!(!gba_game_library_can_clear_selection(&main_window_state, false));

        main_window_state.select_all_repo_roms();

        assert!(gba_game_library_can_clear_selection(&main_window_state, false));
        assert!(!gba_game_library_can_clear_selection(&main_window_state, true));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn gba_game_library_can_launch_selection_requires_selection_and_idle_workspace() {
        let temporary_repository_root = create_temporary_repository_layout("gba-browser-launch-selection");
        let working_directory = temporary_repository_root.join("dolrus");
        let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());

        main_window_state.clear_selected_repo_roms();
        assert!(!gba_game_library_can_launch_selection(&main_window_state, false));

        main_window_state.select_all_repo_roms();
        assert!(gba_game_library_can_launch_selection(&main_window_state, false));

        let (_sender, receiver) = mpsc::channel();
        main_window_state.pending_launch_receiver = Some(receiver);

        assert!(!gba_game_library_can_launch_selection(&main_window_state, true));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn build_test_browse_catalog() -> AppDesktopGbaBrowseCatalog {
        AppDesktopGbaBrowseCatalog {
            rom_entries: vec![
                build_test_browse_entry("Golden Sun.gba"),
                build_test_browse_entry("Metroid Fusion.gba"),
            ],
            unavailable_reason: None,
        }
    }

    fn build_test_browse_entry(file_name: &str) -> AppDesktopGbaBrowseEntry {
        let rom_file_path = PathBuf::from("C:/Projects/Dolrus/game_library/gba").join(file_name);

        AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: file_name.to_owned(),
            cartridge_rom_query: file_name.to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-gba-browser-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("target")).unwrap();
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
