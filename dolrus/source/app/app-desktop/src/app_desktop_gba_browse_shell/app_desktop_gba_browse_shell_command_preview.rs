use std::path::{Path, PathBuf};

use eframe::egui;

use super::app_desktop_gba_browse_shell_selection_state::{
    AppDesktopGbaBrowseShellStagedSelectionSource, build_selected_repo_rom_file_paths, build_selected_repo_rom_queries, plural_suffix,
};
use crate::app_desktop_gba_cli_command::{
    build_direct_gba_multi_open_command_line, build_gba_launch_plan_retry_command_line, build_repo_gba_multi_open_command_line,
};
use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, build_gba_open_launch_plan};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopGbaBrowseShellCommandLine {
    pub(crate) label: &'static str,
    pub(crate) command_line: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopGbaBrowseShellCommandPreview {
    pub(crate) selection_summary_lines: Vec<String>,
    pub(crate) command_lines: Vec<AppDesktopGbaBrowseShellCommandLine>,
    pub(crate) preview_message: Option<String>,
}

pub(crate) fn build_selected_repo_command_preview(
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
) -> AppDesktopGbaBrowseShellCommandPreview {
    let selected_repo_rom_queries = build_selected_repo_rom_queries(browse_catalog, selected_repo_rom_file_paths);
    if selected_repo_rom_queries.is_empty() {
        return AppDesktopGbaBrowseShellCommandPreview {
            selection_summary_lines: Vec::new(),
            command_lines: Vec::new(),
            preview_message: None,
        };
    }

    let mut selection_summary_lines = build_selection_source_summary_lines(
        "Current repo selection",
        &selected_repo_rom_queries
            .iter()
            .map(|rom_query| (*rom_query).to_owned())
            .collect::<Vec<_>>(),
    );
    let mut command_lines = vec![AppDesktopGbaBrowseShellCommandLine {
        label: "desktop-selection",
        command_line: build_repo_gba_multi_open_command_line(&selected_repo_rom_queries),
    }];
    let selected_repo_rom_paths = build_selected_repo_rom_file_paths(selected_repo_rom_file_paths);
    let preview_message = match build_gba_open_launch_plan(working_directory, &selected_repo_rom_paths, None) {
        Ok(launch_plan) => {
            selection_summary_lines = build_launch_plan_selection_summary_lines("Current repo selection", &launch_plan);
            command_lines.push(AppDesktopGbaBrowseShellCommandLine {
                label: "headless-selection",
                command_line: build_gba_headless_bridge_command_line(&launch_plan),
            });
            None
        }
        Err(error) => Some(format!("Current selection headless preview unavailable: {}", error.message())),
    };

    AppDesktopGbaBrowseShellCommandPreview {
        selection_summary_lines,
        command_lines,
        preview_message,
    }
}

pub(crate) fn build_selected_direct_rom_file_command_preview(
    working_directory: &Path,
    selected_direct_rom_file_paths: &[PathBuf],
) -> AppDesktopGbaBrowseShellCommandPreview {
    if selected_direct_rom_file_paths.is_empty() {
        return AppDesktopGbaBrowseShellCommandPreview {
            selection_summary_lines: Vec::new(),
            command_lines: Vec::new(),
            preview_message: None,
        };
    }

    let mut selection_summary_lines = build_selection_source_summary_lines(
        "Current picked-file selection",
        &selected_direct_rom_file_paths
            .iter()
            .map(|rom_file_path| rom_file_path.display().to_string())
            .collect::<Vec<_>>(),
    );
    let mut command_lines = vec![AppDesktopGbaBrowseShellCommandLine {
        label: "desktop-picked-files",
        command_line: build_direct_gba_multi_open_command_line(selected_direct_rom_file_paths),
    }];
    let preview_message = match build_gba_open_launch_plan(working_directory, selected_direct_rom_file_paths, None) {
        Ok(launch_plan) => {
            selection_summary_lines = build_launch_plan_selection_summary_lines("Current picked-file selection", &launch_plan);
            command_lines.push(AppDesktopGbaBrowseShellCommandLine {
                label: "headless-picked-files",
                command_line: build_gba_headless_bridge_command_line(&launch_plan),
            });
            None
        }
        Err(error) => Some(format!("Current picked-file headless preview unavailable: {}", error.message())),
    };

    AppDesktopGbaBrowseShellCommandPreview {
        selection_summary_lines,
        command_lines,
        preview_message,
    }
}

pub(crate) fn build_selection_source_summary_lines(
    selection_label: &str,
    selected_sources: &[String],
) -> Vec<String> {
    let mut selection_summary_lines = vec![format!(
        "{selection_label} spans {} GBA console{}.",
        selected_sources.len(),
        plural_suffix(selected_sources.len()),
    )];
    selection_summary_lines.extend(
        selected_sources
            .iter()
            .enumerate()
            .map(|(console_index, selected_source)| format!("Console {console_index} source: {selected_source}")),
    );

    selection_summary_lines
}

pub(crate) fn build_launch_plan_selection_summary_lines(
    selection_label: &str,
    launch_plan: &AppDesktopGbaLaunchPlan,
) -> Vec<String> {
    let mut selection_summary_lines = vec![format!(
        "{selection_label} spans {} GBA console{}.",
        launch_plan.console_launch_plans().len(),
        plural_suffix(launch_plan.console_launch_plans().len()),
    )];
    selection_summary_lines.extend(
        launch_plan
            .console_launch_plans()
            .iter()
            .map(|console_launch_plan| {
                format!(
                    "Console {}: {} -> {}",
                    console_launch_plan.console_index(),
                    console_launch_plan.cartridge_rom_file_path().display(),
                    console_launch_plan.cartridge_save_output_file_path().display(),
                )
            }),
    );
    selection_summary_lines.push(format!("Bitmap output: {}", launch_plan.bitmap_output_file_path().display()));

    selection_summary_lines
}

pub(crate) fn build_active_staged_selection_command_preview(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
    selected_direct_rom_file_paths: &[PathBuf],
) -> Option<AppDesktopGbaBrowseShellCommandPreview> {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => Some(build_selected_repo_command_preview(
            working_directory,
            browse_catalog,
            selected_repo_rom_file_paths,
        )),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => Some(build_selected_direct_rom_file_command_preview(
            working_directory,
            selected_direct_rom_file_paths,
        )),
        None => None,
    }
}

pub(crate) fn build_browse_shell_command_lines(last_attempted_launch_plan: Option<&AppDesktopGbaLaunchPlan>) -> Vec<AppDesktopGbaBrowseShellCommandLine> {
    let Some(last_attempted_launch_plan) = last_attempted_launch_plan else {
        return Vec::new();
    };

    vec![
        AppDesktopGbaBrowseShellCommandLine {
            label: "desktop-retry",
            command_line: build_gba_launch_plan_retry_command_line(last_attempted_launch_plan),
        },
        AppDesktopGbaBrowseShellCommandLine {
            label: "headless-launch",
            command_line: build_gba_headless_bridge_command_line(last_attempted_launch_plan),
        },
    ]
}

pub(crate) fn show_browse_shell_command_line(
    ui: &mut egui::Ui,
    context: &egui::Context,
    command_line: &AppDesktopGbaBrowseShellCommandLine,
    last_copied_command_label: &mut Option<&'static str>,
) {
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(command_line.label);
            if ui.button("Copy").clicked() {
                context.copy_text(command_line.command_line.clone());
                *last_copied_command_label = Some(command_line.label);
            }
        });
        ui.monospace(&command_line.command_line);
    });
}

pub(crate) fn show_browse_shell_selection_summary(
    ui: &mut egui::Ui,
    selection_summary_lines: &[String],
) {
    let Some((lead_line, detail_lines)) = selection_summary_lines.split_first() else {
        return;
    };

    ui.group(|ui| {
        ui.label(lead_line);
        for detail_line in detail_lines {
            ui.monospace(detail_line);
        }
    });
}

pub(crate) fn build_active_command_preview_section_heading(active_staged_selection_source: AppDesktopGbaBrowseShellStagedSelectionSource) -> &'static str {
    match active_staged_selection_source {
        AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection => "Active repo selection.",
        AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles => "Active picked-file selection.",
    }
}

pub(crate) fn build_active_command_preview_commands_heading(active_staged_selection_source: AppDesktopGbaBrowseShellStagedSelectionSource) -> &'static str {
    match active_staged_selection_source {
        AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection => "Copy-ready commands for the active repo selection.",
        AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles => "Copy-ready commands for the active picked-file selection.",
    }
}

pub(crate) fn show_active_browse_shell_command_preview_section(
    ui: &mut egui::Ui,
    context: &egui::Context,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
    selected_direct_rom_file_paths: &[PathBuf],
    last_copied_command_label: &mut Option<&'static str>,
) -> bool {
    let Some(active_staged_selection_source) = active_staged_selection_source else {
        return false;
    };
    let Some(command_preview) = build_active_staged_selection_command_preview(
        Some(active_staged_selection_source),
        working_directory,
        browse_catalog,
        selected_repo_rom_file_paths,
        selected_direct_rom_file_paths,
    ) else {
        return false;
    };
    if command_preview.selection_summary_lines.is_empty() && command_preview.command_lines.is_empty() && command_preview.preview_message.is_none() {
        return false;
    }

    ui.label(build_active_command_preview_section_heading(active_staged_selection_source));

    if !command_preview.selection_summary_lines.is_empty() {
        show_browse_shell_selection_summary(ui, &command_preview.selection_summary_lines);
    }
    if !command_preview.command_lines.is_empty() {
        ui.label(build_active_command_preview_commands_heading(active_staged_selection_source));
        for command_line in &command_preview.command_lines {
            show_browse_shell_command_line(ui, context, command_line, last_copied_command_label);
        }
    }
    if let Some(preview_message) = &command_preview.preview_message {
        ui.small(preview_message);
    }

    true
}
