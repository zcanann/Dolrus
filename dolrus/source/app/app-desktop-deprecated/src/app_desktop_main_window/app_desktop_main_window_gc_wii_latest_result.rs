use eframe::egui;

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_gc_wii_artifact_open::{
    AppDesktopMainWindowGcWiiArtifactKind, AppDesktopMainWindowGcWiiOpenTarget, gc_wii_open_target_path,
};
use super::app_desktop_main_window_gc_wii_diagnostics_execution::AppDesktopMainWindowGcWiiDiagnosticsResult;
use super::app_desktop_main_window_gc_wii_diagnostics_selection::{format_gc_wii_capture_limit, format_gc_wii_common_key_indexes};
use super::app_desktop_main_window_workspace_widgets::{WorkspaceActionButton, draw_workspace_detail_row, show_workspace_section_header};
use crate::AppDesktopGcWiiDiscDiagnosticsPlan;

const GC_WII_ARTIFACT_BUTTON_ORDER: [AppDesktopMainWindowGcWiiArtifactKind; 4] = [
    AppDesktopMainWindowGcWiiArtifactKind::Manifest,
    AppDesktopMainWindowGcWiiArtifactKind::Inspection,
    AppDesktopMainWindowGcWiiArtifactKind::BootState,
    AppDesktopMainWindowGcWiiArtifactKind::MainDolStep,
];

#[derive(Debug, Eq, PartialEq)]
pub(super) struct AppDesktopMainWindowGcWiiPlanComparisonSummary {
    pub(super) primary_detail: String,
    pub(super) secondary_detail: Option<String>,
    pub(super) trailing_text: String,
    pub(super) is_ok: bool,
}

impl AppDesktopMainWindowState {
    pub(crate) fn show_gc_wii_diagnostics_latest_result_section(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
        background_task_in_progress: bool,
    ) {
        let Some(last_gc_wii_diagnostics_result) = self.last_gc_wii_diagnostics_result.clone() else {
            return;
        };

        user_interface.add_space(12.0);
        show_workspace_section_header(
            user_interface,
            "Latest Result",
            "Summary fields are loaded back from the shared manifest and bundle artifacts written by the headless diagnostics command.",
        );
        user_interface.add_space(8.0);

        let latest_result_row = draw_workspace_detail_row(
            user_interface,
            &format!(
                "{} {}",
                last_gc_wii_diagnostics_result
                    .diagnostics_summary
                    .console_name(),
                last_gc_wii_diagnostics_result.diagnostics_summary.game_title()
            ),
            &format!(
                "Disc ID: {} | Diagnostics Directory: {}",
                last_gc_wii_diagnostics_result.diagnostics_summary.disc_id(),
                last_gc_wii_diagnostics_result
                    .diagnostics_manifest
                    .diagnostics_directory_path()
                    .display()
            ),
            Some(&format!(
                "Manifest: {}",
                gc_wii_open_target_path(
                    &last_gc_wii_diagnostics_result,
                    AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Manifest),
                )
                .display()
            )),
            &build_gc_wii_latest_result_summary_trailing_text(&last_gc_wii_diagnostics_result),
            false,
            true,
            &self.build_gc_wii_latest_result_actions(background_task_in_progress),
        );
        if latest_result_row.button_clicked("Run Current Selection") {
            self.launch_selected_gc_wii_disc_diagnostics();
            context.request_repaint();
        }
        if latest_result_row.button_clicked("Run Again") {
            self.launch_last_gc_wii_diagnostics_again();
            context.request_repaint();
        }

        user_interface.add_space(8.0);
        if let Some(plan_comparison_summary) = self.build_current_gc_wii_diagnostics_plan_comparison_summary() {
            draw_workspace_detail_row(
                user_interface,
                "Current Selection",
                &plan_comparison_summary.primary_detail,
                plan_comparison_summary.secondary_detail.as_deref(),
                &plan_comparison_summary.trailing_text,
                false,
                plan_comparison_summary.is_ok,
                &[],
            );
            user_interface.add_space(6.0);
        }

        let diagnostics_directory_target = AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory;
        let diagnostics_directory_path = gc_wii_open_target_path(&last_gc_wii_diagnostics_result, diagnostics_directory_target);
        let diagnostics_directory_exists = diagnostics_directory_path.is_dir();
        let diagnostics_directory_row = draw_workspace_detail_row(
            user_interface,
            "Diagnostics Directory",
            &format!("Path: {}", diagnostics_directory_path.display()),
            Some("Open the persisted GC/Wii diagnostics bundle directory in the host file manager."),
            if diagnostics_directory_exists { "Present" } else { "Missing" },
            false,
            diagnostics_directory_exists,
            &[WorkspaceActionButton::new(
                "Open",
                diagnostics_directory_exists,
                false,
            )],
        );
        if diagnostics_directory_row.button_clicked("Open") {
            self.open_last_gc_wii_target_or_record_error(diagnostics_directory_target);
        }
        user_interface.add_space(6.0);

        for artifact_kind in GC_WII_ARTIFACT_BUTTON_ORDER {
            let artifact_target = AppDesktopMainWindowGcWiiOpenTarget::Artifact(artifact_kind);
            let artifact_file_path = gc_wii_open_target_path(&last_gc_wii_diagnostics_result, artifact_target);
            let artifact_row = draw_workspace_detail_row(
                user_interface,
                artifact_kind.button_label(),
                &format!("Path: {}", artifact_file_path.display()),
                Some("Open the shared diagnostics JSON file with the default application registered on this host."),
                if artifact_file_path.is_file() { "Present" } else { "Missing" },
                false,
                artifact_file_path.is_file(),
                &[WorkspaceActionButton::new(
                    "Open",
                    artifact_file_path.is_file(),
                    false,
                )],
            );
            if artifact_row.button_clicked("Open") {
                self.open_last_gc_wii_target_or_record_error(artifact_target);
            }
            user_interface.add_space(6.0);
        }
    }

    fn should_offer_run_current_gc_wii_selection_action(&self) -> bool {
        matches!(
            (self.build_current_gc_wii_diagnostics_plan(), self.last_gc_wii_diagnostics_result.as_ref()),
            (Some(current_diagnostics_plan), Some(last_gc_wii_diagnostics_result))
                if current_diagnostics_plan != last_gc_wii_diagnostics_result.diagnostics_plan
        )
    }

    pub(super) fn build_gc_wii_latest_result_actions(
        &self,
        background_task_in_progress: bool,
    ) -> Vec<WorkspaceActionButton<'static>> {
        let mut actions = Vec::new();
        if self.should_offer_run_current_gc_wii_selection_action() {
            actions.push(WorkspaceActionButton::new("Run Current Selection", !background_task_in_progress, true));
        }
        actions.push(WorkspaceActionButton::new("Run Again", !background_task_in_progress, false));
        actions
    }

    pub(super) fn current_gc_wii_diagnostics_selection_matches_last_result(&self) -> bool {
        matches!(
            (self.build_current_gc_wii_diagnostics_plan(), self.last_gc_wii_diagnostics_result.as_ref()),
            (Some(current_diagnostics_plan), Some(last_gc_wii_diagnostics_result))
                if current_diagnostics_plan == last_gc_wii_diagnostics_result.diagnostics_plan
        )
    }

    pub(super) fn build_current_gc_wii_diagnostics_plan_comparison_summary(&self) -> Option<AppDesktopMainWindowGcWiiPlanComparisonSummary> {
        let last_gc_wii_diagnostics_result = self.last_gc_wii_diagnostics_result.as_ref()?;
        let Some(current_diagnostics_plan) = self.build_current_gc_wii_diagnostics_plan() else {
            return Some(AppDesktopMainWindowGcWiiPlanComparisonSummary {
                primary_detail: "No live GC/Wii selection is staged. Run Again will reuse the latest successful diagnostics plan.".to_owned(),
                secondary_detail: Some(format!(
                    "Last disc: {}",
                    last_gc_wii_diagnostics_result
                        .diagnostics_plan
                        .disc_file_path()
                        .display()
                )),
                trailing_text: "No live selection".to_owned(),
                is_ok: false,
            });
        };

        if current_diagnostics_plan == last_gc_wii_diagnostics_result.diagnostics_plan {
            return Some(AppDesktopMainWindowGcWiiPlanComparisonSummary {
                primary_detail: "Current dock selection matches the latest successful diagnostics plan.".to_owned(),
                secondary_detail: Some("Run, Run Again, and copied commands all target the same disc and bundle settings.".to_owned()),
                trailing_text: "Matches".to_owned(),
                is_ok: true,
            });
        }

        let changed_fields = build_gc_wii_diagnostics_plan_difference_labels(&current_diagnostics_plan, &last_gc_wii_diagnostics_result.diagnostics_plan);
        let changed_field_count = changed_fields.len();
        let changed_field_suffix = if changed_field_count == 1 { "" } else { "s" };

        Some(AppDesktopMainWindowGcWiiPlanComparisonSummary {
            primary_detail: format!(
                "Current dock selection differs from the latest successful diagnostics plan in {changed_field_count} setting{changed_field_suffix}."
            ),
            secondary_detail: Some(format!(
                "Changed: {}. Run Current Selection uses the live dock state; Run Again reuses the latest successful bundle.",
                changed_fields.join(", ")
            )),
            trailing_text: format!("{changed_field_count} changed"),
            is_ok: false,
        })
    }
}

fn build_gc_wii_latest_result_summary_trailing_text(last_gc_wii_diagnostics_result: &AppDesktopMainWindowGcWiiDiagnosticsResult) -> String {
    let capture_address_range_text = match (
        last_gc_wii_diagnostics_result
            .diagnostics_manifest
            .main_dol_capture_address_range_start_hex
            .as_deref(),
        last_gc_wii_diagnostics_result
            .diagnostics_manifest
            .main_dol_capture_address_range_end_exclusive_hex
            .as_deref(),
    ) {
        (Some(start_address), Some(end_address_exclusive)) => {
            format!("[{start_address}, {end_address_exclusive})")
        }
        _ => "disabled".to_owned(),
    };
    let common_key_indexes_text = format_gc_wii_common_key_indexes(
        &last_gc_wii_diagnostics_result
            .diagnostics_manifest
            .wii_common_key_indexes,
    );

    format!(
        "{} | {} | ap{} | {} instr | tr{} | r{} w{} | {} | keys={}",
        last_gc_wii_diagnostics_result
            .diagnostics_summary
            .boot_program_counter_hex(),
        last_gc_wii_diagnostics_result
            .diagnostics_summary
            .main_dol_stop_reason(),
        last_gc_wii_diagnostics_result
            .diagnostics_manifest
            .maximum_apploader_callback_instruction_count,
        last_gc_wii_diagnostics_result
            .diagnostics_manifest
            .main_dol_instruction_count,
        last_gc_wii_diagnostics_result
            .diagnostics_manifest
            .main_dol_trace_instruction_count,
        format_gc_wii_capture_limit(
            last_gc_wii_diagnostics_result
                .diagnostics_manifest
                .main_dol_read_capture_limit
        ),
        format_gc_wii_capture_limit(
            last_gc_wii_diagnostics_result
                .diagnostics_manifest
                .main_dol_write_capture_limit
        ),
        capture_address_range_text,
        common_key_indexes_text,
    )
}

fn build_gc_wii_diagnostics_plan_difference_labels(
    current_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    last_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Vec<&'static str> {
    let mut difference_labels = Vec::new();

    if current_diagnostics_plan.disc_file_path() != last_diagnostics_plan.disc_file_path() {
        difference_labels.push("disc");
    }
    if current_diagnostics_plan.diagnostics_directory_path() != last_diagnostics_plan.diagnostics_directory_path() {
        difference_labels.push("diagnostics directory");
    }
    if current_diagnostics_plan.gamecube_ipl_file_path() != last_diagnostics_plan.gamecube_ipl_file_path() {
        difference_labels.push("GameCube IPL");
    }
    if current_diagnostics_plan.maximum_apploader_callback_instruction_count() != last_diagnostics_plan.maximum_apploader_callback_instruction_count() {
        difference_labels.push("apploader limit");
    }
    if current_diagnostics_plan.main_dol_instruction_count() != last_diagnostics_plan.main_dol_instruction_count() {
        difference_labels.push("main-DOL instructions");
    }
    if current_diagnostics_plan.main_dol_trace_instruction_count() != last_diagnostics_plan.main_dol_trace_instruction_count() {
        difference_labels.push("main-DOL trace count");
    }
    if current_diagnostics_plan.main_dol_read_capture_limit() != last_diagnostics_plan.main_dol_read_capture_limit() {
        difference_labels.push("read capture limit");
    }
    if current_diagnostics_plan.main_dol_write_capture_limit() != last_diagnostics_plan.main_dol_write_capture_limit() {
        difference_labels.push("write capture limit");
    }
    if current_diagnostics_plan.main_dol_capture_address_range() != last_diagnostics_plan.main_dol_capture_address_range() {
        difference_labels.push("capture address range");
    }
    if current_diagnostics_plan.wii_common_keys() != last_diagnostics_plan.wii_common_keys() {
        difference_labels.push("Wii common keys");
    }

    difference_labels
}
