use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::AppDesktopGbaLaunchPlan;

use super::app_desktop_main_window_selection_state::plural_suffix;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopMainWindowLaunchFailure {
    pub(crate) error_message: String,
    pub(crate) attempted_rom_file_paths: Vec<PathBuf>,
    pub(crate) attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
}

impl AppDesktopMainWindowLaunchFailure {
    pub(crate) fn new(
        error_message: impl Into<String>,
        attempted_rom_file_paths: Vec<PathBuf>,
        attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    ) -> Self {
        Self {
            error_message: error_message.into(),
            attempted_rom_file_paths,
            attempted_launch_plan,
        }
    }
}

pub(crate) fn build_launch_failure_summary_lines(launch_failure: &AppDesktopMainWindowLaunchFailure) -> Vec<String> {
    let mut summary_lines = if let Some(attempted_launch_plan) = launch_failure.attempted_launch_plan.as_ref() {
        let console_launch_plans = attempted_launch_plan.console_launch_plans();
        let mut summary_lines = vec![format!(
            "Last attempt failed for {} game{}.",
            console_launch_plans.len(),
            plural_suffix(console_launch_plans.len()),
        )];

        summary_lines.extend(console_launch_plans.iter().map(|console_launch_plan| {
            format!(
                "Console {}: {}",
                console_launch_plan.console_index(),
                console_launch_plan.cartridge_rom_file_path().display(),
            )
        }));
        summary_lines.extend(attempted_launch_plan.render_output_summary_lines());

        summary_lines
    } else if launch_failure.attempted_rom_file_paths.is_empty() {
        vec!["Last attempt failed before a launch plan was built.".to_owned()]
    } else {
        let mut summary_lines = vec![format!(
            "Last attempt failed for {} game{} before a launch plan was built.",
            launch_failure.attempted_rom_file_paths.len(),
            plural_suffix(launch_failure.attempted_rom_file_paths.len()),
        )];
        summary_lines.extend(
            launch_failure
                .attempted_rom_file_paths
                .iter()
                .map(|attempted_rom_file_path| attempted_rom_file_path.display().to_string()),
        );
        summary_lines
    };

    summary_lines.push(format!("Reason: {}", launch_failure.error_message));
    summary_lines.push(build_launch_failure_retry_summary_line(launch_failure));
    summary_lines
}

fn build_launch_failure_retry_summary_line(launch_failure: &AppDesktopMainWindowLaunchFailure) -> String {
    if launch_failure.attempted_launch_plan.is_some() {
        return "Retry: available from Output Actions.".to_owned();
    }

    "Retry: unavailable because the attempt did not produce a reusable launch plan.".to_owned()
}
