use std::path::Path;

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_command_preview::AppDesktopMainWindowCommandLine;
use super::app_desktop_main_window_gc_wii_direct_execution::{gc_wii_direct_boot_state_artifact_file_path, gc_wii_direct_main_dol_step_artifact_file_path};
use super::app_desktop_main_window_gc_wii_plan_comparison::gc_wii_diagnostics_plans_match;
use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_gc_wii_headless_bridge::{
    build_gc_wii_boot_state_headless_bridge_command_line, build_gc_wii_desktop_retry_command_line, build_gc_wii_headless_bridge_command_line,
    build_gc_wii_inspection_headless_bridge_command_line, build_gc_wii_main_dol_step_headless_bridge_command_line,
};

impl AppDesktopMainWindowState {
    pub(super) fn build_gc_wii_diagnostics_command_lines(&self) -> Vec<AppDesktopMainWindowCommandLine> {
        let current_diagnostics_plan = self.build_current_gc_wii_diagnostics_plan();
        let last_successful_diagnostics_plan = self
            .last_gc_wii_diagnostics_result
            .as_ref()
            .map(|last_gc_wii_diagnostics_result| last_gc_wii_diagnostics_result.diagnostics_plan.clone());
        let mut command_lines = Vec::new();

        if let Some(current_diagnostics_plan) = current_diagnostics_plan.as_ref() {
            command_lines.extend(build_gc_wii_diagnostics_command_lines_for_plan(
                &self.working_directory,
                current_diagnostics_plan,
                "desktop-current-selection",
                "headless-current-selection",
                "headless-current-inspect",
                "headless-current-boot-state",
                "headless-current-main-dol-step",
            ));
        }

        if let Some(last_successful_diagnostics_plan) = last_successful_diagnostics_plan.as_ref() {
            let should_include_last_successful_commands = current_diagnostics_plan
                .as_ref()
                .map_or(true, |current_diagnostics_plan| {
                    !gc_wii_diagnostics_plans_match(&self.working_directory, current_diagnostics_plan, last_successful_diagnostics_plan)
                });
            if should_include_last_successful_commands {
                command_lines.extend(build_gc_wii_diagnostics_command_lines_for_plan(
                    &self.working_directory,
                    last_successful_diagnostics_plan,
                    "desktop-last-successful",
                    "headless-last-successful",
                    "headless-last-successful-inspect",
                    "headless-last-successful-boot-state",
                    "headless-last-successful-main-dol-step",
                ));
            }
        }

        command_lines
    }
}

fn build_gc_wii_diagnostics_command_lines_for_plan(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    desktop_label: &'static str,
    headless_label: &'static str,
    inspect_label: &'static str,
    boot_state_label: &'static str,
    main_dol_step_label: &'static str,
) -> Vec<AppDesktopMainWindowCommandLine> {
    let mut command_lines = vec![
        AppDesktopMainWindowCommandLine {
            label: desktop_label,
            command_line: build_gc_wii_desktop_retry_command_line(diagnostics_plan),
        },
        AppDesktopMainWindowCommandLine {
            label: headless_label,
            command_line: build_gc_wii_headless_bridge_command_line(diagnostics_plan),
        },
    ];
    command_lines.extend(build_gc_wii_direct_command_lines_for_plan(
        working_directory,
        diagnostics_plan,
        inspect_label,
        boot_state_label,
        main_dol_step_label,
    ));

    command_lines
}

fn build_gc_wii_direct_command_lines_for_plan(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    inspect_label: &'static str,
    boot_state_label: &'static str,
    main_dol_step_label: &'static str,
) -> Vec<AppDesktopMainWindowCommandLine> {
    let direct_boot_state_artifact_file_path = gc_wii_direct_boot_state_artifact_file_path(working_directory, diagnostics_plan);
    let direct_main_dol_step_artifact_file_path = gc_wii_direct_main_dol_step_artifact_file_path(working_directory, diagnostics_plan);

    vec![
        AppDesktopMainWindowCommandLine {
            label: inspect_label,
            command_line: build_gc_wii_inspection_headless_bridge_command_line(diagnostics_plan),
        },
        AppDesktopMainWindowCommandLine {
            label: boot_state_label,
            command_line: build_gc_wii_boot_state_headless_bridge_command_line(diagnostics_plan, direct_boot_state_artifact_file_path.as_path()),
        },
        AppDesktopMainWindowCommandLine {
            label: main_dol_step_label,
            command_line: build_gc_wii_main_dol_step_headless_bridge_command_line(diagnostics_plan, direct_main_dol_step_artifact_file_path.as_path()),
        },
    ]
}
