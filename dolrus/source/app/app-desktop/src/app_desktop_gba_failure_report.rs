use std::path::PathBuf;

use crate::AppDesktopGbaBrowseCatalog;
use crate::AppDesktopGbaLaunchPlan;
use crate::app_desktop_command_line::build_command_line_from_tokens;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGbaFailureSurfaceSpec {
    failure_phase: String,
    failure_message: String,
    requested_arguments: Vec<String>,
    requested_command_line: String,
    attempted_rom_file_paths: Vec<PathBuf>,
    attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    browse_catalog: Option<AppDesktopGbaBrowseCatalog>,
}

impl AppDesktopGbaFailureSurfaceSpec {
    pub fn new(
        arguments: &[String],
        failure_phase: impl Into<String>,
        failure_message: impl Into<String>,
        attempted_rom_file_paths: Vec<PathBuf>,
        attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
        browse_catalog: Option<AppDesktopGbaBrowseCatalog>,
    ) -> Self {
        let requested_command_line = build_command_line_from_tokens(std::iter::once("app-desktop").chain(arguments.iter().map(String::as_str)));

        Self {
            failure_phase: failure_phase.into(),
            failure_message: failure_message.into(),
            requested_arguments: arguments.to_vec(),
            requested_command_line,
            attempted_rom_file_paths,
            attempted_launch_plan,
            browse_catalog,
        }
    }

    pub fn failure_phase(&self) -> &str {
        &self.failure_phase
    }

    pub fn failure_message(&self) -> &str {
        &self.failure_message
    }

    pub fn requested_command_line(&self) -> &str {
        &self.requested_command_line
    }

    pub fn requested_arguments(&self) -> &[String] {
        &self.requested_arguments
    }

    pub fn attempted_rom_file_paths(&self) -> &[PathBuf] {
        &self.attempted_rom_file_paths
    }

    pub fn attempted_launch_plan(&self) -> Option<&AppDesktopGbaLaunchPlan> {
        self.attempted_launch_plan.as_ref()
    }

    pub fn browse_catalog(&self) -> Option<&AppDesktopGbaBrowseCatalog> {
        self.browse_catalog.as_ref()
    }
}
