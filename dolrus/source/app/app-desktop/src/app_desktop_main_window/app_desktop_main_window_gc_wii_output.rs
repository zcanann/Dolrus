use eframe::egui::{self, Align, Layout, RichText, UiBuilder, vec2};

use super::AppDesktopMainWindowGcWiiOutputKind;
use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_gc_wii_direct_artifact_summary::build_gc_wii_direct_artifact_row_summary;
use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use super::app_desktop_main_window_workspace_widgets::{WorkspaceActionButton, draw_workspace_detail_row, show_workspace_section_header};

impl AppDesktopMainWindowState {
    pub(crate) fn show_gc_wii_output_section(
        &mut self,
        user_interface: &mut egui::Ui,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        user_interface.add_space(12.0);
        show_workspace_section_header(
            user_interface,
            "Output",
            "This dock can run direct GC/Wii inspection, direct boot-state capture, direct main-DOL step, and the shared diagnostics bundle while keeping the latest successful diagnostics artifacts available for reopen and rerun workflows.",
        );
        user_interface.add_space(8.0);

        let output_text = self.last_gc_wii_output_text.clone();

        if let Some(output_source_label) = self.gc_wii_output_source_label() {
            user_interface.label(RichText::new(output_source_label).color(workspace_theme.foreground_preview));
            user_interface.add_space(6.0);
        }

        if let Some(AppDesktopMainWindowGcWiiOutputKind::Direct(direct_execution_kind)) = self.last_gc_wii_output_kind
            && let Some(artifact_kind) = direct_execution_kind.artifact_kind()
            && let Some(direct_artifact_file_path) = self.direct_gc_wii_artifact_file_path(artifact_kind)
        {
            let artifact_file_exists = direct_artifact_file_path.is_file();
            let artifact_row_summary = build_gc_wii_direct_artifact_row_summary(direct_artifact_file_path, artifact_kind);
            let artifact_row = draw_workspace_detail_row(
                user_interface,
                artifact_kind.title(),
                &artifact_row_summary.primary_detail,
                artifact_row_summary.secondary_detail.as_deref(),
                &artifact_row_summary.trailing_text,
                false,
                artifact_row_summary.is_ok,
                &[WorkspaceActionButton::new("Open", artifact_file_exists, false)],
            );
            if artifact_row.button_clicked("Open") {
                self.open_last_gc_wii_direct_artifact_or_record_error(artifact_kind);
            }
            user_interface.add_space(6.0);
        }

        if let Some(output_message) = self.gc_wii_output_message(output_text.as_ref()) {
            user_interface.label(RichText::new(output_message).color(workspace_theme.foreground_preview));
            return;
        }

        let Some(output_text) = output_text.as_deref() else {
            return;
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
            .id_salt("gc_wii_diagnostics_output")
            .auto_shrink([false, false])
            .show(&mut inner_user_interface, |inner_user_interface| {
                inner_user_interface.scope(|inner_user_interface| {
                    inner_user_interface.visuals_mut().override_text_color = Some(workspace_theme.foreground);
                    inner_user_interface.monospace(output_text);
                });
            });
    }

    fn gc_wii_output_message(
        &self,
        output_text: Option<&String>,
    ) -> Option<&'static str> {
        if let Some(direct_execution_kind) = self.pending_gc_wii_direct_execution_kind {
            Some(direct_execution_kind.pending_output_message())
        } else if self.pending_gc_wii_diagnostics_receiver.is_some() {
            Some("Running GC/Wii diagnostics...")
        } else if output_text.is_none() {
            Some("No GC/Wii output recorded yet.")
        } else {
            None
        }
    }

    fn gc_wii_output_source_label(&self) -> Option<&'static str> {
        match self.last_gc_wii_output_kind {
            Some(AppDesktopMainWindowGcWiiOutputKind::Diagnostics) => Some("Latest output source: GC/Wii diagnostics bundle."),
            Some(AppDesktopMainWindowGcWiiOutputKind::Direct(direct_execution_kind)) => Some(direct_execution_kind.output_source_label()),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc;

    use crate::AppDesktopGbaBrowseCatalog;

    use super::super::AppDesktopMainWindowGcWiiOutputKind;
    use super::super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind;
    use super::AppDesktopMainWindowState;

    fn build_empty_browse_catalog() -> AppDesktopGbaBrowseCatalog {
        AppDesktopGbaBrowseCatalog {
            rom_entries: Vec::new(),
            unavailable_reason: None,
        }
    }

    #[test]
    fn gc_wii_output_message_reports_pending_direct_execution_before_other_states() {
        let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_empty_browse_catalog());
        let (_direct_execution_sender, direct_execution_receiver) = mpsc::channel();
        main_window_state.pending_gc_wii_direct_execution_receiver = Some(direct_execution_receiver);
        main_window_state.pending_gc_wii_direct_execution_kind = Some(AppDesktopMainWindowGcWiiDirectExecutionKind::BootState);

        assert_eq!(main_window_state.gc_wii_output_message(None), Some("Running GC/Wii boot-state capture..."));
    }

    #[test]
    fn gc_wii_output_message_reports_an_empty_state_without_recorded_output() {
        let main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_empty_browse_catalog());

        assert_eq!(main_window_state.gc_wii_output_message(None), Some("No GC/Wii output recorded yet."));
    }

    #[test]
    fn gc_wii_output_source_label_reports_the_latest_direct_output_kind() {
        let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_empty_browse_catalog());
        main_window_state.last_gc_wii_output_kind = Some(AppDesktopMainWindowGcWiiOutputKind::Direct(
            AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep,
        ));

        assert_eq!(
            main_window_state.gc_wii_output_source_label(),
            Some("Latest output source: GC/Wii direct main-DOL step.")
        );
    }
}
