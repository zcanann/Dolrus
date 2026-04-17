use std::path::Path;

use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke};

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use super::app_desktop_main_window_workspace_widgets::{draw_workspace_action_button, draw_workspace_list_row, show_workspace_section_header};

impl AppDesktopMainWindowState {
    pub(crate) fn show_gc_wii_diagnostics_browser_panel(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        self.show_gc_wii_diagnostics_action_bar(user_interface, context, background_task_in_progress);
        user_interface.add_space(8.0);
        self.show_gc_wii_diagnostics_error_banner(user_interface, workspace_theme);
        self.show_gc_wii_repo_disc_browser(user_interface, workspace_theme);
        user_interface.add_space(8.0);
    }

    fn show_gc_wii_diagnostics_action_bar(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
        background_task_in_progress: bool,
    ) {
        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(user_interface, "Pick Disc", !background_task_in_progress, true).clicked() {
                self.pick_gc_wii_disc_file_selection();
            }

            if draw_workspace_action_button(user_interface, "Refresh Repo Discs", !background_task_in_progress, false).clicked() {
                self.refresh_gc_wii_browse_catalog_or_record_error();
            }

            if draw_workspace_action_button(
                user_interface,
                "Pick GameCube IPL",
                gc_wii_browser_can_pick_gamecube_ipl(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.pick_gamecube_ipl_file_selection();
            }

            if draw_workspace_action_button(
                user_interface,
                "Clear Disc",
                gc_wii_browser_can_clear_disc(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.clear_selected_gc_wii_disc_file();
            }

            if draw_workspace_action_button(
                user_interface,
                "Clear GameCube IPL",
                gc_wii_browser_can_clear_gamecube_ipl(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.clear_selected_gamecube_ipl_file();
            }

            if draw_workspace_action_button(
                user_interface,
                "Run Diagnostics",
                gc_wii_browser_can_run_diagnostics(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.launch_selected_gc_wii_disc_diagnostics();
                context.request_repaint();
            }
        });
    }

    fn show_gc_wii_diagnostics_error_banner(
        &self,
        user_interface: &mut egui::Ui,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        let Some(last_gc_wii_error_message) = &self.last_gc_wii_error_message else {
            return;
        };

        Frame::new()
            .fill(user_interface.visuals().faint_bg_color)
            .stroke(Stroke::new(1.0, workspace_theme.danger))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(10))
            .show(user_interface, |user_interface| {
                user_interface.colored_label(workspace_theme.danger, RichText::new(last_gc_wii_error_message).strong());
            });
        user_interface.add_space(8.0);
    }

    fn show_gc_wii_repo_disc_browser(
        &mut self,
        user_interface: &mut egui::Ui,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        show_workspace_section_header(
            user_interface,
            "Repo GC/Wii Discs",
            "Choose a disc image from the repo game_library/ directory to fill the current diagnostics target without browsing for a raw path.",
        );
        user_interface.add_space(8.0);

        if self.gc_wii_browse_catalog.disc_entries().is_empty() {
            for empty_state_line in self.gc_wii_game_library_empty_state_lines() {
                user_interface.label(RichText::new(empty_state_line).color(workspace_theme.foreground_preview));
            }
            return;
        }

        let browse_entries = self.gc_wii_browse_catalog.disc_entries().to_vec();
        for browse_entry in browse_entries {
            let disc_file_path = browse_entry.disc_file_path().to_path_buf();
            let selected = self.gc_wii_diagnostics_selection.selected_disc_file_path() == Some(disc_file_path.as_path());
            if draw_workspace_list_row(
                user_interface,
                browse_entry.disc_file_name(),
                &browse_entry.browse_subtitle(),
                browse_entry.browse_status(),
                selected,
                true,
            )
            .on_hover_text(browse_entry.browse_hover_details())
            .clicked()
            {
                self.select_gc_wii_browse_catalog_disc(&disc_file_path);
            }
        }
    }

    fn gc_wii_game_library_empty_state_lines(&self) -> Vec<String> {
        if let Some(unavailable_reason) = self.gc_wii_browse_catalog.unavailable_reason() {
            return vec![
                "Repo GC/Wii library is currently unavailable.".to_owned(),
                unavailable_reason.to_owned(),
                "Use Pick Disc for a direct image, then Refresh Repo Discs after the repo library is restored.".to_owned(),
            ];
        }

        vec![
            "No repo GC/Wii disc images are currently available.".to_owned(),
            "Add `.iso`, `.gcm`, `.wbfs`, or `.ciso` files under `game_library/`, or use Pick Disc for a direct image.".to_owned(),
        ]
    }

    pub(crate) fn select_gc_wii_browse_catalog_disc(
        &mut self,
        selected_disc_file_path: &Path,
    ) {
        if self.gc_wii_diagnostics_selection.selected_disc_file_path() == Some(selected_disc_file_path) {
            self.clear_selected_gc_wii_disc_file();
            return;
        }

        self.set_selected_gc_wii_disc_file_path(selected_disc_file_path.to_path_buf());
    }
}

fn gc_wii_browser_can_pick_gamecube_ipl(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress
        && main_window_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path()
            .is_some()
}

fn gc_wii_browser_can_clear_disc(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress
        && main_window_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path()
            .is_some()
}

fn gc_wii_browser_can_clear_gamecube_ipl(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress
        && main_window_state
            .gc_wii_diagnostics_selection
            .selected_gamecube_ipl_file_path()
            .is_some()
}

fn gc_wii_browser_can_run_diagnostics(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress
        && main_window_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path()
            .is_some()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGcWiiBrowseCatalog};

    use super::{
        AppDesktopMainWindowState, gc_wii_browser_can_clear_disc, gc_wii_browser_can_clear_gamecube_ipl, gc_wii_browser_can_pick_gamecube_ipl,
        gc_wii_browser_can_run_diagnostics,
    };

    fn build_empty_browse_catalog() -> AppDesktopGbaBrowseCatalog {
        AppDesktopGbaBrowseCatalog {
            rom_entries: Vec::new(),
            unavailable_reason: None,
        }
    }

    #[test]
    fn gc_wii_game_library_empty_state_lines_report_an_unavailable_repo_catalog() {
        let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_empty_browse_catalog());
        main_window_state.gc_wii_browse_catalog = AppDesktopGcWiiBrowseCatalog {
            disc_entries: Vec::new(),
            unavailable_reason: Some("repo unavailable".to_owned()),
        };

        assert_eq!(
            main_window_state.gc_wii_game_library_empty_state_lines(),
            vec![
                "Repo GC/Wii library is currently unavailable.".to_owned(),
                "repo unavailable".to_owned(),
                "Use Pick Disc for a direct image, then Refresh Repo Discs after the repo library is restored.".to_owned(),
            ]
        );
    }

    #[test]
    fn gc_wii_game_library_empty_state_lines_report_missing_repo_disc_images() {
        let main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_empty_browse_catalog());

        assert_eq!(
            main_window_state.gc_wii_game_library_empty_state_lines(),
            vec![
                "No repo GC/Wii disc images are currently available.".to_owned(),
                "Add `.iso`, `.gcm`, `.wbfs`, or `.ciso` files under `game_library/`, or use Pick Disc for a direct image.".to_owned(),
            ]
        );
    }

    #[test]
    fn gc_wii_browser_action_enablement_tracks_selection_and_background_state() {
        let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_empty_browse_catalog());

        assert!(!gc_wii_browser_can_pick_gamecube_ipl(&main_window_state, false));
        assert!(!gc_wii_browser_can_clear_disc(&main_window_state, false));
        assert!(!gc_wii_browser_can_clear_gamecube_ipl(&main_window_state, false));
        assert!(!gc_wii_browser_can_run_diagnostics(&main_window_state, false));

        main_window_state.set_selected_gc_wii_disc_file_path(PathBuf::from("C:/roms/Mario Kart Wii.iso"));

        assert!(gc_wii_browser_can_pick_gamecube_ipl(&main_window_state, false));
        assert!(gc_wii_browser_can_clear_disc(&main_window_state, false));
        assert!(!gc_wii_browser_can_clear_gamecube_ipl(&main_window_state, false));
        assert!(gc_wii_browser_can_run_diagnostics(&main_window_state, false));

        main_window_state.set_selected_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin"));

        assert!(gc_wii_browser_can_clear_gamecube_ipl(&main_window_state, false));
        assert!(!gc_wii_browser_can_pick_gamecube_ipl(&main_window_state, true));
        assert!(!gc_wii_browser_can_clear_disc(&main_window_state, true));
        assert!(!gc_wii_browser_can_clear_gamecube_ipl(&main_window_state, true));
        assert!(!gc_wii_browser_can_run_diagnostics(&main_window_state, true));
    }
}
