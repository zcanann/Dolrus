use eframe::egui::{self, RichText};

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_selection_state::{AppDesktopMainWindowStagedSelectionSource, build_direct_rom_file_selection_details};
use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use super::app_desktop_main_window_workspace_widgets::{
    WorkspaceActionButton, draw_workspace_action_button, draw_workspace_detail_row, show_workspace_section_header,
};

impl AppDesktopMainWindowState {
    pub(crate) fn show_staged_session_contents(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        let background_task_in_progress = self.background_task_in_progress();
        let active_staged_selection_source = self.active_staged_selection_source();

        show_workspace_section_header(
            user_interface,
            "Staged Selections",
            &self.active_staged_selection_summary_line(active_staged_selection_source),
        );
        user_interface.add_space(8.0);
        self.show_staged_selection_action_bar(user_interface, background_task_in_progress);
        user_interface.add_space(12.0);
        self.show_repo_staged_selection_section(user_interface, background_task_in_progress, active_staged_selection_source);
        user_interface.add_space(12.0);
        self.show_direct_staged_selection_section(user_interface, background_task_in_progress, active_staged_selection_source);
    }

    fn show_staged_selection_action_bar(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
    ) {
        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(
                user_interface,
                "Launch Active Selection",
                staged_selection_can_launch_active_selection(self, background_task_in_progress),
                self.has_active_selection(),
            )
            .clicked()
            {
                self.launch_active_staged_selection();
            }
        });
    }

    fn show_repo_staged_selection_section(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    ) {
        show_workspace_section_header(
            user_interface,
            "Game Library Selection",
            if active_staged_selection_source == Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) {
                "Games currently selected from the repo library. This source is active for launch."
            } else {
                "Games currently selected from the repo library."
            },
        );
        user_interface.add_space(8.0);
        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(
                user_interface,
                "Use Repo Selection",
                staged_selection_can_use_repo_selection(self, background_task_in_progress),
                active_staged_selection_source == Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            )
            .clicked()
            {
                self.make_repo_selection_active();
            }

            if draw_workspace_action_button(
                user_interface,
                "Launch Repo",
                staged_selection_can_launch_repo_selection(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.launch_selected_repo_roms();
            }

            if draw_workspace_action_button(
                user_interface,
                "Clear Repo",
                staged_selection_can_clear_repo_selection(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.clear_selected_repo_roms();
            }
        });
        user_interface.add_space(8.0);

        if self.selected_repo_rom_file_paths.is_empty() {
            user_interface
                .label(RichText::new("No games are currently selected in Game Library.").color(AppDesktopWorkspaceTheme::default().foreground_preview));
            return;
        }

        let selected_repo_rom_file_paths = self.selected_repo_rom_file_paths.clone();
        let mut removed_repo_rom_file_path = None;

        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            user_interface.spacing_mut().item_spacing.y = 6.0;

            for rom_file_path in &selected_repo_rom_file_paths {
                let browse_entry = self
                    .browse_catalog
                    .rom_entries()
                    .iter()
                    .find(|browse_entry| browse_entry.cartridge_rom_file_path() == rom_file_path.as_path());

                let save_file_path = browse_entry.map(|entry| entry.cartridge_save_file_path().to_path_buf());
                let save_status = browse_entry
                    .map(|entry| entry.cartridge_save_file_exists())
                    .unwrap_or(false);
                let display_title = browse_entry
                    .map(|entry| entry.browse_title().to_owned())
                    .unwrap_or_else(|| rom_file_path.display().to_string());
                let display_subtitle = browse_entry
                    .map(|entry| entry.browse_subtitle())
                    .unwrap_or_else(|| rom_file_path.display().to_string());
                let display_trailing_text = browse_entry
                    .map(|entry| entry.browse_status())
                    .unwrap_or_else(|| if save_status { "Save present" } else { "Save missing" }.to_owned());

                let actions = [WorkspaceActionButton::new("Remove", true, true)];
                let row_response = draw_workspace_detail_row(
                    user_interface,
                    &display_title,
                    &display_subtitle,
                    save_file_path
                        .as_ref()
                        .map(|path| format!("Save: {}", path.display()))
                        .as_deref(),
                    &display_trailing_text,
                    false,
                    save_status,
                    &actions,
                );

                if row_response.button_clicked("Remove") {
                    removed_repo_rom_file_path = Some(rom_file_path.clone());
                }
            }
        });

        if let Some(removed_repo_rom_file_path) = removed_repo_rom_file_path {
            self.remove_selected_repo_rom_file_path(&removed_repo_rom_file_path);
        }
    }

    fn show_direct_staged_selection_section(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    ) {
        show_workspace_section_header(
            user_interface,
            "Picked Files",
            if active_staged_selection_source == Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) {
                "ROM files chosen outside the repo library. This source is active for launch."
            } else {
                "ROM files chosen outside the repo library."
            },
        );
        user_interface.add_space(8.0);
        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(user_interface, "Pick ROM Files", !background_task_in_progress, false).clicked() {
                self.pick_direct_rom_file_selection();
            }

            if draw_workspace_action_button(
                user_interface,
                "Use Picked Files",
                staged_selection_can_use_direct_selection(self, background_task_in_progress),
                active_staged_selection_source == Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles),
            )
            .clicked()
            {
                self.make_direct_selection_active();
            }

            if draw_workspace_action_button(
                user_interface,
                "Launch Picked Files",
                staged_selection_can_launch_direct_selection(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.launch_selected_direct_rom_files();
            }

            if draw_workspace_action_button(
                user_interface,
                "Clear Picked Files",
                staged_selection_can_clear_direct_selection(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.clear_selected_direct_rom_files();
            }
        });
        user_interface.add_space(8.0);

        if self.selected_direct_rom_file_paths.is_empty() {
            let workspace_theme = AppDesktopWorkspaceTheme::default();
            user_interface.label(RichText::new("No ROM files have been picked yet.").color(workspace_theme.foreground_preview));
            user_interface.label(RichText::new("Use Pick ROM Files to choose a ROM outside the game library.").color(workspace_theme.foreground_preview));
            return;
        }

        let mut removed_rom_file_path = None;
        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            user_interface.spacing_mut().item_spacing.y = 6.0;

            for rom_file_path in &self.selected_direct_rom_file_paths {
                let direct_rom_selection_details = build_direct_rom_file_selection_details(rom_file_path);
                let actions = [WorkspaceActionButton::new("Remove", true, true)];
                let row_response = draw_workspace_detail_row(
                    user_interface,
                    &direct_rom_selection_details.display_title,
                    &direct_rom_selection_details.primary_detail,
                    Some(&direct_rom_selection_details.secondary_detail),
                    &direct_rom_selection_details.trailing_text,
                    false,
                    direct_rom_selection_details.save_file_exists,
                    &actions,
                );

                if row_response.button_clicked("Remove") {
                    removed_rom_file_path = Some(rom_file_path.clone());
                }
            }
        });
        if let Some(removed_rom_file_path) = removed_rom_file_path {
            self.remove_selected_direct_rom_file_path(&removed_rom_file_path);
        }
    }
}

fn staged_selection_can_launch_active_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.has_active_selection()
}

fn staged_selection_can_use_repo_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.has_repo_selection()
}

fn staged_selection_can_launch_repo_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.has_repo_selection()
}

fn staged_selection_can_clear_repo_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.has_repo_selection()
}

fn staged_selection_can_use_direct_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.has_direct_selection()
}

fn staged_selection_can_launch_direct_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.has_direct_selection()
}

fn staged_selection_can_clear_direct_selection(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.has_direct_selection()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry};

    #[test]
    fn staged_selection_can_launch_active_selection_requires_an_active_source() {
        let temporary_repository_root = create_temporary_repository_layout("staged-selection-launch-active");
        let working_directory = temporary_repository_root.join("dolrus");
        let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());

        assert!(!staged_selection_can_launch_active_selection(&main_window_state, false));

        main_window_state.select_all_repo_roms();
        assert!(staged_selection_can_launch_active_selection(&main_window_state, false));
        assert!(!staged_selection_can_launch_active_selection(&main_window_state, true));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn staged_selection_can_use_repo_selection_requires_repo_entries_and_idle_workspace() {
        let temporary_repository_root = create_temporary_repository_layout("staged-selection-use-repo");
        let working_directory = temporary_repository_root.join("dolrus");
        let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());

        assert!(!staged_selection_can_use_repo_selection(&main_window_state, false));

        main_window_state.select_all_repo_roms();
        assert!(staged_selection_can_use_repo_selection(&main_window_state, false));
        assert!(staged_selection_can_launch_repo_selection(&main_window_state, false));
        assert!(staged_selection_can_clear_repo_selection(&main_window_state, false));
        assert!(!staged_selection_can_use_repo_selection(&main_window_state, true));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn staged_selection_can_use_direct_selection_requires_picked_files_and_idle_workspace() {
        let temporary_repository_root = create_temporary_repository_layout("staged-selection-use-direct");
        let working_directory = temporary_repository_root.join("dolrus");
        let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());
        let direct_rom_file_path = temporary_repository_root
            .join("external-roms")
            .join("Golden Sun.gba");
        fs::create_dir_all(direct_rom_file_path.parent().unwrap()).unwrap();
        fs::write(&direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        main_window_state.selected_direct_rom_file_paths = vec![direct_rom_file_path];

        assert!(staged_selection_can_use_direct_selection(&main_window_state, false));
        assert!(staged_selection_can_launch_direct_selection(&main_window_state, false));
        assert!(staged_selection_can_clear_direct_selection(&main_window_state, false));

        let (_sender, receiver) = mpsc::channel();
        main_window_state.pending_launch_receiver = Some(receiver);

        assert!(!staged_selection_can_use_direct_selection(&main_window_state, true));
        assert!(!staged_selection_can_launch_direct_selection(&main_window_state, true));
        assert!(!staged_selection_can_clear_direct_selection(&main_window_state, true));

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
        let temporary_repository_root = std::env::temp_dir().join(format!(
            "dolrus-app-desktop-staged-selection-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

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
