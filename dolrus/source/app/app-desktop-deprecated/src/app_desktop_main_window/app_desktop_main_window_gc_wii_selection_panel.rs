use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke};

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_gc_wii_diagnostics_selection::{format_gc_wii_common_key_bytes, format_gc_wii_common_key_indexes};
use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use super::app_desktop_main_window_workspace_widgets::{WorkspaceActionButton, draw_workspace_action_button, draw_workspace_detail_row};

impl AppDesktopMainWindowState {
    pub(crate) fn show_gc_wii_diagnostics_selection_panel(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        let Some(selected_gc_wii_disc_file_path) = self.gc_wii_diagnostics_selection.selected_disc_file_path() else {
            user_interface.label(
                RichText::new("No GC/Wii disc file is selected yet. Use Pick Disc or choose a repo disc above to target a GameCube or Wii image.")
                    .color(workspace_theme.foreground_preview),
            );
            return;
        };

        let row_response = draw_workspace_detail_row(
            user_interface,
            &selected_gc_wii_disc_file_path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .unwrap_or("Selected Disc")
                .to_owned(),
            &format!("Disc: {}", selected_gc_wii_disc_file_path.display()),
            Some(&build_gc_wii_selection_diagnostics_directory_detail(self)),
            build_gc_wii_selection_trailing_text(self),
            false,
            self.last_gc_wii_error_message.is_none(),
            &[
                WorkspaceActionButton::new("Run", !background_task_in_progress, false),
                WorkspaceActionButton::new("Inspect", !background_task_in_progress, false),
                WorkspaceActionButton::new("Boot State", !background_task_in_progress, false),
                WorkspaceActionButton::new("Main DOL", !background_task_in_progress, false),
                WorkspaceActionButton::new("Clear", !background_task_in_progress, false),
            ],
        );

        if row_response.button_clicked("Run") {
            self.launch_selected_gc_wii_disc_diagnostics();
            context.request_repaint();
        }
        if row_response.button_clicked("Inspect") {
            self.launch_selected_gc_wii_disc_inspection();
            context.request_repaint();
        }
        if row_response.button_clicked("Boot State") {
            self.launch_selected_gc_wii_disc_boot_state();
            context.request_repaint();
        }
        if row_response.button_clicked("Main DOL") {
            self.launch_selected_gc_wii_disc_main_dol_step();
            context.request_repaint();
        }
        if row_response.button_clicked("Clear") {
            self.clear_selected_gc_wii_disc_file();
        }

        user_interface.add_space(8.0);
        self.show_gc_wii_gamecube_ipl_selection_row(user_interface, background_task_in_progress, workspace_theme);
        user_interface.add_space(8.0);
        self.show_gc_wii_common_keys_panel(user_interface, background_task_in_progress, workspace_theme);
    }

    fn show_gc_wii_gamecube_ipl_selection_row(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        if let Some(selected_gamecube_ipl_file_path) = self
            .gc_wii_diagnostics_selection
            .selected_gamecube_ipl_file_path()
        {
            let ipl_title = selected_gamecube_ipl_file_path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .unwrap_or("GameCube IPL")
                .to_owned();
            let row_response = draw_workspace_detail_row(
                user_interface,
                &ipl_title,
                &format!("GameCube IPL: {}", selected_gamecube_ipl_file_path.display()),
                Some("Applied when the selected disc is a GameCube optical image. Wii discs ignore this optional firmware input."),
                build_gc_wii_gamecube_ipl_trailing_text(self),
                false,
                self.last_gc_wii_error_message.is_none(),
                &[WorkspaceActionButton::new(
                    "Clear",
                    !background_task_in_progress,
                    false,
                )],
            );

            if row_response.button_clicked("Clear") {
                self.clear_selected_gamecube_ipl_file();
            }
        } else {
            user_interface.label(
                RichText::new("No GameCube IPL file is selected. Pick GameCube IPL to include optional firmware for GameCube disc boots.")
                    .color(workspace_theme.foreground_preview),
            );
        }
    }

    fn show_gc_wii_common_keys_panel(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        Frame::new()
            .fill(workspace_theme.background_panel)
            .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(8))
            .show(user_interface, |user_interface| {
                let configured_wii_common_key_indexes = self
                    .gc_wii_diagnostics_selection
                    .wii_common_keys()
                    .iter()
                    .map(|(common_key_index, _)| *common_key_index)
                    .collect::<Vec<_>>();
                user_interface.horizontal(|user_interface| {
                    user_interface.label(
                        RichText::new("Wii Common Keys")
                            .strong()
                            .color(workspace_theme.foreground),
                    );
                    user_interface.add_space(user_interface.available_width());
                    user_interface.label(
                        RichText::new(format!(
                            "indexes={}",
                            format_gc_wii_common_key_indexes(&configured_wii_common_key_indexes)
                        ))
                        .color(workspace_theme.foreground),
                    );
                });
                user_interface.add_space(6.0);
                user_interface.label(
                    RichText::new(
                        "Optional partition decryption keys for Wii optical media. Add or replace by key index. GameCube discs ignore these values. Hex accepts 32 digits with optional 0x prefixes or underscores.",
                    )
                    .color(workspace_theme.foreground_preview),
                );
                user_interface.add_space(6.0);
                user_interface.horizontal(|user_interface| {
                    user_interface.label(RichText::new("Index").color(workspace_theme.foreground));
                    let index_response = user_interface.add_enabled(
                        !background_task_in_progress,
                        egui::DragValue::new(&mut self.gc_wii_common_key_input_index)
                            .range(0..=u8::MAX)
                            .speed(1.0),
                    );
                    if index_response.changed() {
                        self.last_gc_wii_error_message = None;
                        self.last_copied_command_label = None;
                    }

                    user_interface.add_space(12.0);
                    user_interface.label(RichText::new("Key").color(workspace_theme.foreground));
                    let key_edit_response = user_interface.add_enabled(
                        !background_task_in_progress,
                        egui::TextEdit::singleline(&mut self.gc_wii_common_key_input_hex)
                            .desired_width(280.0)
                            .hint_text("42424242424242424242424242424242"),
                    );
                    if key_edit_response.changed() {
                        self.last_gc_wii_error_message = None;
                        self.last_copied_command_label = None;
                    }
                });
                user_interface.add_space(6.0);
                user_interface.horizontal_wrapped(|user_interface| {
                    if draw_workspace_action_button(
                        user_interface,
                        "Add Or Replace Key",
                        !background_task_in_progress,
                        !self.gc_wii_common_key_input_hex.trim().is_empty(),
                    )
                    .clicked()
                    {
                        self.add_or_update_gc_wii_common_key_from_input();
                    }
                    if draw_workspace_action_button(
                        user_interface,
                        "Clear Keys",
                        !background_task_in_progress && !self.gc_wii_diagnostics_selection.wii_common_keys().is_empty(),
                        false,
                    )
                    .clicked()
                    {
                        self.clear_gc_wii_common_keys();
                    }
                });

                if self.gc_wii_diagnostics_selection.wii_common_keys().is_empty() {
                    user_interface.add_space(6.0);
                    user_interface.label(
                        RichText::new(
                            "No Wii common keys are configured yet. Add one here to let the shared diagnostics bundle decrypt Wii partitions without leaving the dock.",
                        )
                        .color(workspace_theme.foreground_preview),
                    );
                } else {
                    let configured_wii_common_keys = self.gc_wii_diagnostics_selection.wii_common_keys().to_vec();
                    for (common_key_index, common_key_bytes) in configured_wii_common_keys {
                        user_interface.add_space(6.0);
                        let row_response = draw_workspace_detail_row(
                            user_interface,
                            &format!("Wii Common Key {common_key_index}"),
                            &format!("Key: {}", format_gc_wii_common_key_bytes(common_key_bytes)),
                            Some("Included in the shared GC/Wii diagnostics command line and manifest as an index-only record."),
                            "Configured",
                            false,
                            true,
                            &[WorkspaceActionButton::new("Remove", !background_task_in_progress, false)],
                        );
                        if row_response.button_clicked("Remove") {
                            self.remove_gc_wii_common_key(common_key_index);
                        }
                    }
                }
            });
    }
}

pub(super) fn build_gc_wii_selection_diagnostics_directory_detail(main_window_state: &AppDesktopMainWindowState) -> String {
    let diagnostics_directory_text = main_window_state
        .build_current_gc_wii_diagnostics_plan()
        .map(|diagnostics_plan| {
            diagnostics_plan
                .diagnostics_directory_path()
                .display()
                .to_string()
        })
        .or_else(|| {
            main_window_state
                .last_gc_wii_diagnostics_result
                .as_ref()
                .map(|diagnostics_result| {
                    diagnostics_result
                        .diagnostics_plan
                        .diagnostics_directory_path()
                        .display()
                        .to_string()
                })
        })
        .unwrap_or_else(|| "<unavailable>".to_owned());

    format!("Diagnostics Directory: {diagnostics_directory_text}")
}

pub(super) fn build_gc_wii_selection_trailing_text(main_window_state: &AppDesktopMainWindowState) -> &'static str {
    if main_window_state.pending_gc_wii_diagnostics_receiver.is_some()
        || main_window_state
            .pending_gc_wii_direct_execution_receiver
            .is_some()
    {
        "Running"
    } else if main_window_state.current_gc_wii_diagnostics_selection_matches_last_result() {
        "Ready"
    } else {
        "Selected"
    }
}

fn build_gc_wii_gamecube_ipl_trailing_text(main_window_state: &AppDesktopMainWindowState) -> &'static str {
    if main_window_state.current_gc_wii_diagnostics_selection_matches_last_result() {
        "Included"
    } else {
        "Optional"
    }
}
