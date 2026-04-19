use std::path::PathBuf;

use eframe::egui::{self, Align, Layout, RichText, UiBuilder, vec2};

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_command_preview::{build_main_window_command_lines, show_main_window_command_line, show_main_window_selection_summary};
use super::app_desktop_main_window_launch_failure::build_launch_failure_summary_lines;
use super::app_desktop_main_window_launch_summary::build_launch_result_summary_lines;
use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use super::app_desktop_main_window_workspace_widgets::{draw_workspace_action_button, show_workspace_section_header};

impl AppDesktopMainWindowState {
    pub(crate) fn show_launch_output_contents(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
    ) {
        let workspace_theme = AppDesktopWorkspaceTheme::default();
        let message = if self.last_launch_failure.is_some() {
            Some("The most recent launch failed before producing a new output surface.")
        } else {
            match (&self.last_launch_result, self.last_attempted_launch_plan.is_some()) {
                (None, false) => Some("No output recorded yet."),
                (None, true) => Some("No output was recorded for the most recent launch."),
                (Some(last_launch_result), _) if last_launch_result.headless_output.is_empty() => Some("The headless bridge completed without stdout output."),
                _ => None,
            }
        };

        let outer_rectangle = user_interface.available_rect_before_wrap();
        let inner_rectangle = outer_rectangle.shrink2(vec2(8.0, 4.0));
        let mut inner_user_interface = user_interface.new_child(
            UiBuilder::new()
                .max_rect(inner_rectangle)
                .layout(Layout::top_down(Align::Min)),
        );
        inner_user_interface.set_clip_rect(inner_rectangle);

        egui::ScrollArea::vertical()
            .id_salt("launch_output")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut inner_user_interface, |inner_user_interface| {
                self.show_launch_output_action_bar(inner_user_interface, context);

                if let Some(last_launch_failure) = &self.last_launch_failure {
                    show_workspace_section_header(
                        inner_user_interface,
                        "Last Failure",
                        "The most recent GBA launch attempt failed before a fresh output surface was available.",
                    );
                    inner_user_interface.add_space(8.0);
                    show_main_window_selection_summary(inner_user_interface, &build_launch_failure_summary_lines(last_launch_failure));
                    let failure_command_lines = build_main_window_command_lines(last_launch_failure.attempted_launch_plan.as_ref());
                    if !failure_command_lines.is_empty() {
                        inner_user_interface.add_space(8.0);
                        show_workspace_section_header(
                            inner_user_interface,
                            "Failure Commands",
                            "Copy-ready commands for retrying or replaying the failed launch attempt outside the dock.",
                        );
                        inner_user_interface.add_space(8.0);
                        for command_line in failure_command_lines {
                            show_main_window_command_line(inner_user_interface, context, &command_line, &mut self.last_copied_command_label);
                            inner_user_interface.add_space(8.0);
                        }
                    }
                    inner_user_interface.separator();
                    inner_user_interface.add_space(8.0);
                }

                if self.last_launch_failure.is_none()
                    && let Some((bitmap_file_path, bitmap_width, bitmap_height, bitmap_viewer_open_error_message, open_bitmap_viewer_button_label)) =
                        self.current_bitmap_capture_launch_surface()
                {
                    show_workspace_section_header(
                        inner_user_interface,
                        "Bitmap Capture",
                        "This launch published a docked bitmap capture that can also be reopened in a separate native viewer.",
                    );
                    inner_user_interface.add_space(8.0);
                    inner_user_interface
                        .label(RichText::new(format!("Current bitmap output: '{}'.", bitmap_file_path.display())).color(workspace_theme.foreground_preview));
                    inner_user_interface
                        .label(RichText::new(format!("Capture size: {} x {} pixels.", bitmap_width, bitmap_height)).color(workspace_theme.foreground_preview));
                    inner_user_interface.add_space(8.0);
                    if draw_workspace_action_button(inner_user_interface, open_bitmap_viewer_button_label, true, true).clicked() {
                        self.open_last_bitmap_capture_in_native_viewer_or_record_error();
                        context.request_repaint();
                    }
                    inner_user_interface.add_space(8.0);
                    if let Some(bitmap_viewer_open_error_message) = bitmap_viewer_open_error_message {
                        inner_user_interface
                            .label(RichText::new(format!("Bitmap viewer open failed: {bitmap_viewer_open_error_message}")).color(workspace_theme.danger));
                    } else {
                        inner_user_interface.label(
                            RichText::new("Open the published bitmap in a separate native viewer without leaving the output dock.")
                                .color(workspace_theme.foreground_preview),
                        );
                    }
                    inner_user_interface.separator();
                    inner_user_interface.add_space(8.0);
                }

                if self.last_launch_failure.is_none()
                    && let Some((html_viewer_output_file_path, html_viewer_open_error_message, open_html_viewer_button_label)) =
                        self.current_html_viewer_launch_surface()
                {
                    show_workspace_section_header(
                        inner_user_interface,
                        "HTML Viewer",
                        "This launch published external browser output instead of a docked bitmap capture.",
                    );
                    inner_user_interface.add_space(8.0);
                    inner_user_interface.label(
                        RichText::new(format!("Current HTML output: '{}'.", html_viewer_output_file_path.display())).color(workspace_theme.foreground_preview),
                    );
                    inner_user_interface.add_space(8.0);
                    if draw_workspace_action_button(inner_user_interface, open_html_viewer_button_label, true, true).clicked() {
                        self.reopen_last_html_viewer_output_or_record_error();
                        context.request_repaint();
                    }
                    inner_user_interface.add_space(8.0);
                    if let Some(html_viewer_open_error_message) = html_viewer_open_error_message {
                        inner_user_interface
                            .label(RichText::new(format!("Browser open failed: {html_viewer_open_error_message}")).color(workspace_theme.danger));
                    } else {
                        inner_user_interface.label(
                            RichText::new("Reopen the exported HTML viewer here without leaving the output dock.").color(workspace_theme.foreground_preview),
                        );
                    }
                    inner_user_interface.separator();
                    inner_user_interface.add_space(8.0);
                }

                if let Some(last_launch_result) = &self.last_launch_result {
                    show_workspace_section_header(
                        inner_user_interface,
                        if self.last_launch_failure.is_some() {
                            "Last Successful Launch"
                        } else {
                            "Last Launch"
                        },
                        if self.last_launch_failure.is_some() {
                            "Structured summary of the most recent successful owner-visible GBA launch."
                        } else {
                            "Structured summary of the latest owner-visible GBA launch."
                        },
                    );
                    inner_user_interface.add_space(8.0);
                    show_main_window_selection_summary(inner_user_interface, &build_launch_result_summary_lines(last_launch_result));
                    inner_user_interface.add_space(8.0);
                }

                if let Some(message) = message {
                    inner_user_interface.label(RichText::new(message).color(workspace_theme.foreground));
                } else if let Some(last_launch_result) = &self.last_launch_result {
                    inner_user_interface.scope(|inner_user_interface| {
                        inner_user_interface.visuals_mut().override_text_color = Some(workspace_theme.foreground);
                        inner_user_interface.monospace(&last_launch_result.headless_output);
                    });
                }
            });
    }

    fn show_launch_output_action_bar(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
    ) {
        let background_task_in_progress = self.background_task_in_progress();
        let bitmap_capture_launch_surface = self.current_bitmap_capture_launch_surface();
        let html_viewer_launch_surface = self.current_html_viewer_launch_surface();

        show_workspace_section_header(user_interface, "Output Actions", launch_output_actions_description(self));
        user_interface.add_space(8.0);
        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(
                user_interface,
                "Retry Failed Launch",
                launch_output_can_retry_failed_launch(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.launch_last_failed_gba_launch_again();
                context.request_repaint();
            }

            if draw_workspace_action_button(
                user_interface,
                launch_output_rerun_button_label(self),
                launch_output_can_rerun_last_launch(self, background_task_in_progress),
                false,
            )
            .clicked()
            {
                self.launch_last_successful_gba_launch_again();
                context.request_repaint();
            }

            if let Some((_bitmap_file_path, _bitmap_width, _bitmap_height, _bitmap_viewer_open_error_message, open_bitmap_viewer_button_label)) =
                bitmap_capture_launch_surface
            {
                if draw_workspace_action_button(user_interface, open_bitmap_viewer_button_label, true, false).clicked() {
                    self.open_last_bitmap_capture_in_native_viewer_or_record_error();
                    context.request_repaint();
                }
            }

            if let Some((_html_viewer_output_file_path, _html_viewer_open_error_message, open_html_viewer_button_label)) = html_viewer_launch_surface {
                if draw_workspace_action_button(user_interface, open_html_viewer_button_label, true, false).clicked() {
                    self.reopen_last_html_viewer_output_or_record_error();
                    context.request_repaint();
                }
            }
        });
        user_interface.add_space(12.0);
    }

    pub(crate) fn current_bitmap_capture_launch_surface(&self) -> Option<(PathBuf, usize, usize, Option<String>, &'static str)> {
        self.last_launch_result.as_ref().and_then(|last_launch_result| {
            last_launch_result
                .bitmap_capture
                .as_ref()
                .map(|bitmap_capture| {
                    (
                        bitmap_capture.file_path().to_path_buf(),
                        bitmap_capture.width(),
                        bitmap_capture.height(),
                        last_launch_result.bitmap_viewer_open_error_message.clone(),
                        "Open Bitmap Viewer",
                    )
                })
        })
    }

    pub(crate) fn current_html_viewer_launch_surface(&self) -> Option<(PathBuf, Option<String>, &'static str)> {
        self.last_launch_result.as_ref().and_then(|last_launch_result| {
            last_launch_result
                .launch_plan
                .html_viewer_output_file_path()
                .map(|html_viewer_output_file_path| {
                    (
                        html_viewer_output_file_path.to_path_buf(),
                        last_launch_result.html_viewer_open_error_message.clone(),
                        if last_launch_result.opened_html_viewer_file_path.is_some() {
                            "Open Viewer Again"
                        } else {
                            "Open HTML Viewer"
                        },
                    )
                })
        })
    }
}

fn launch_output_actions_description(main_window_state: &AppDesktopMainWindowState) -> &'static str {
    if main_window_state.last_launch_failure.is_some() {
        "Retry the failed GBA launch, rerun the latest successful launch, or reopen the latest published viewer surfaces without leaving this dock."
    } else {
        "Rerun the latest successful GBA launch or reopen its published viewer surfaces without leaving this dock."
    }
}

fn launch_output_can_retry_failed_launch(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress
        && main_window_state
            .last_launch_failure
            .as_ref()
            .and_then(|launch_failure| launch_failure.attempted_launch_plan.as_ref())
            .is_some()
}

fn launch_output_can_rerun_last_launch(
    main_window_state: &AppDesktopMainWindowState,
    background_task_in_progress: bool,
) -> bool {
    !background_task_in_progress && main_window_state.last_launch_result.is_some()
}

fn launch_output_rerun_button_label(main_window_state: &AppDesktopMainWindowState) -> &'static str {
    if main_window_state.last_launch_failure.is_some() {
        "Rerun Last Successful Launch"
    } else {
        "Rerun Last Launch"
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::super::app_desktop_main_window_launch_failure::AppDesktopMainWindowLaunchFailure;
    use super::*;
    use crate::{
        AppDesktopGbaBitmapCapture, AppDesktopGbaBrowseCatalog, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind,
    };

    #[test]
    fn launch_output_can_rerun_last_launch_requires_a_last_successful_launch_and_idle_workspace() {
        let temporary_repository_root = create_temporary_repository_layout("launch-output-rerun-last-launch");
        let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_empty_browse_catalog());

        assert!(!launch_output_can_rerun_last_launch(&main_window_state, false));

        main_window_state.last_launch_result = Some(build_test_launch_result());
        assert!(launch_output_can_rerun_last_launch(&main_window_state, false));
        assert!(!launch_output_can_rerun_last_launch(&main_window_state, true));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn launch_output_can_retry_failed_launch_requires_a_failed_launch_plan_and_idle_workspace() {
        let temporary_repository_root = create_temporary_repository_layout("launch-output-retry-failed");
        let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_empty_browse_catalog());

        assert!(!launch_output_can_retry_failed_launch(&main_window_state, false));

        main_window_state.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure::new(
            "launch failed".to_owned(),
            vec![PathBuf::from(
                "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
            )],
            None,
        ));
        assert!(!launch_output_can_retry_failed_launch(&main_window_state, false));

        main_window_state.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure::new(
            "launch failed".to_owned(),
            vec![PathBuf::from(
                "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
            )],
            Some(build_test_launch_plan()),
        ));
        assert!(launch_output_can_retry_failed_launch(&main_window_state, false));
        assert!(!launch_output_can_retry_failed_launch(&main_window_state, true));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn launch_output_rerun_button_label_mentions_the_last_successful_launch_after_a_failure() {
        let temporary_repository_root = create_temporary_repository_layout("launch-output-rerun-button-label");
        let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_empty_browse_catalog());
        main_window_state.last_launch_result = Some(build_test_launch_result());

        assert_eq!(launch_output_rerun_button_label(&main_window_state), "Rerun Last Launch");

        main_window_state.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure::new(
            "launch failed".to_owned(),
            vec![PathBuf::from(
                "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
            )],
            Some(build_test_launch_plan()),
        ));

        assert_eq!(launch_output_rerun_button_label(&main_window_state), "Rerun Last Successful Launch");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn build_empty_browse_catalog() -> AppDesktopGbaBrowseCatalog {
        AppDesktopGbaBrowseCatalog {
            rom_entries: Vec::new(),
            unavailable_reason: None,
        }
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root =
            std::env::temp_dir().join(format!("dolrus-app-desktop-launch-output-{test_name}-{}-{unique_suffix}", std::process::id()));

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

    fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some("C:/Projects/Dolrus/game_library/gba_bios.bin".into()),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
            bitmap_output_file_path: None,
        }
    }

    fn build_test_launch_result() -> super::super::app_desktop_main_window_launch_execution::AppDesktopMainWindowLaunchResult {
        super::super::app_desktop_main_window_launch_execution::AppDesktopMainWindowLaunchResult {
            launch_plan: build_test_launch_plan(),
            headless_output: "Published frames: 1.".to_owned(),
            bitmap_capture: Some(AppDesktopGbaBitmapCapture::new_for_tests(
                "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
                240,
                160,
                vec![0u8; 240 * 160 * 4],
            )),
            bitmap_viewer_open_error_message: None,
            opened_html_viewer_file_path: None,
            html_viewer_open_error_message: None,
        }
    }
}
