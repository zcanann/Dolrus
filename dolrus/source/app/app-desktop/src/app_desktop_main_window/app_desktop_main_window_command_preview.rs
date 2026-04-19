use eframe::egui::{self, Align, Frame, Label, Layout, Margin, RichText, Stroke};
use epaint::CornerRadius;

#[cfg(feature = "gc-wii")]
use std::path::{Path, PathBuf};

#[cfg(feature = "gc-wii")]
use super::app_desktop_main_window_selection_state::{AppDesktopMainWindowStagedSelectionSource, build_selected_repo_rom_queries, plural_suffix};
use crate::AppDesktopGbaLaunchPlan;
use crate::app_desktop_gba_cli_command::build_gba_launch_plan_retry_command_line;
#[cfg(feature = "gc-wii")]
use crate::app_desktop_gba_cli_command::{
    build_direct_gba_cartridge_inspect_command_line, build_direct_gba_multi_open_command_line, build_repo_gba_cartridge_inspect_command_line,
    build_repo_gba_multi_open_command_line,
};
#[cfg(feature = "gc-wii")]
use crate::app_desktop_gba_launch_plan::{
    build_gba_open_bitmap_launch_plan_with_search_root, build_gba_open_html_and_bitmap_launch_plan_with_search_root,
    build_gba_open_launch_plan_with_search_root,
};
use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
#[cfg(feature = "gc-wii")]
use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaRenderOutputKind};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowCommandLine {
    pub(crate) label: &'static str,
    pub(crate) command_line: String,
}

#[cfg(feature = "gc-wii")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowCommandPreview {
    pub(crate) selection_summary_lines: Vec<String>,
    pub(crate) command_lines: Vec<AppDesktopMainWindowCommandLine>,
    pub(crate) preview_message: Option<String>,
}

#[cfg(feature = "gc-wii")]
pub(crate) fn build_selected_repo_command_preview(
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
    render_output_kind: AppDesktopGbaRenderOutputKind,
) -> AppDesktopMainWindowCommandPreview {
    let selected_repo_rom_queries = build_selected_repo_rom_queries(browse_catalog, selected_repo_rom_file_paths);
    if selected_repo_rom_queries.is_empty() {
        return AppDesktopMainWindowCommandPreview {
            selection_summary_lines: Vec::new(),
            command_lines: Vec::new(),
            preview_message: None,
        };
    }

    let mut selection_summary_lines = build_selection_source_summary_lines(
        "Game Library Selection",
        &selected_repo_rom_queries
            .iter()
            .map(|rom_query| (*rom_query).to_owned())
            .collect::<Vec<_>>(),
    );
    let mut command_lines = vec![AppDesktopMainWindowCommandLine {
        label: "desktop-selection",
        command_line: build_repo_gba_multi_open_command_line(&selected_repo_rom_queries),
    }];
    let selected_repo_rom_paths = selected_repo_rom_file_paths.to_vec();
    let preview_message = match build_launch_plan_for_preview(working_directory, &selected_repo_rom_paths, render_output_kind) {
        Ok(launch_plan) => {
            selection_summary_lines = build_launch_plan_selection_summary_lines("Game Library Selection", &launch_plan);
            command_lines[0].command_line = build_gba_launch_plan_retry_command_line(&launch_plan);
            command_lines.push(AppDesktopMainWindowCommandLine {
                label: "headless-selection",
                command_line: build_gba_headless_bridge_command_line(&launch_plan),
            });
            if let Some(inspect_command_line) =
                build_single_repo_selection_inspect_command_line(browse_catalog, selected_repo_rom_file_paths, &selected_repo_rom_queries)
            {
                command_lines.push(AppDesktopMainWindowCommandLine {
                    label: "headless-inspect",
                    command_line: inspect_command_line,
                });
            }
            None
        }
        Err(error) => Some(format!("Current selection headless preview unavailable: {}", error.message())),
    };

    AppDesktopMainWindowCommandPreview {
        selection_summary_lines,
        command_lines,
        preview_message,
    }
}

#[cfg(feature = "gc-wii")]
pub(crate) fn build_selected_direct_rom_file_command_preview(
    working_directory: &Path,
    selected_direct_rom_file_paths: &[PathBuf],
    render_output_kind: AppDesktopGbaRenderOutputKind,
) -> AppDesktopMainWindowCommandPreview {
    if selected_direct_rom_file_paths.is_empty() {
        return AppDesktopMainWindowCommandPreview {
            selection_summary_lines: Vec::new(),
            command_lines: Vec::new(),
            preview_message: None,
        };
    }

    let mut selection_summary_lines = build_selection_source_summary_lines(
        "Picked Files",
        &selected_direct_rom_file_paths
            .iter()
            .map(|rom_file_path| rom_file_path.display().to_string())
            .collect::<Vec<_>>(),
    );
    let mut command_lines = vec![AppDesktopMainWindowCommandLine {
        label: "desktop-picked-files",
        command_line: build_direct_gba_multi_open_command_line(selected_direct_rom_file_paths),
    }];
    let preview_message = match build_launch_plan_for_preview(working_directory, selected_direct_rom_file_paths, render_output_kind) {
        Ok(launch_plan) => {
            selection_summary_lines = build_launch_plan_selection_summary_lines("Picked Files", &launch_plan);
            command_lines[0].command_line = build_gba_launch_plan_retry_command_line(&launch_plan);
            command_lines.push(AppDesktopMainWindowCommandLine {
                label: "headless-picked-files",
                command_line: build_gba_headless_bridge_command_line(&launch_plan),
            });
            if let Some(inspect_command_line) = build_single_direct_selection_inspect_command_line(selected_direct_rom_file_paths) {
                command_lines.push(AppDesktopMainWindowCommandLine {
                    label: "headless-inspect",
                    command_line: inspect_command_line,
                });
            }
            None
        }
        Err(error) => Some(format!("Current picked-file headless preview unavailable: {}", error.message())),
    };

    AppDesktopMainWindowCommandPreview {
        selection_summary_lines,
        command_lines,
        preview_message,
    }
}

#[cfg(feature = "gc-wii")]
pub(crate) fn build_selection_source_summary_lines(
    selection_label: &str,
    selected_sources: &[String],
) -> Vec<String> {
    let mut selection_summary_lines = vec![format!(
        "{selection_label}: {} game{}.",
        selected_sources.len(),
        plural_suffix(selected_sources.len()),
    )];
    selection_summary_lines.extend(
        selected_sources
            .iter()
            .map(|selected_source| selected_source.to_owned()),
    );

    selection_summary_lines
}

#[cfg(feature = "gc-wii")]
pub(crate) fn build_launch_plan_selection_summary_lines(
    selection_label: &str,
    launch_plan: &AppDesktopGbaLaunchPlan,
) -> Vec<String> {
    let mut selection_summary_lines = vec![format!(
        "{selection_label}: {} game{}.",
        launch_plan.console_launch_plans().len(),
        plural_suffix(launch_plan.console_launch_plans().len()),
    )];
    selection_summary_lines.extend(
        launch_plan
            .console_launch_plans()
            .iter()
            .map(|console_launch_plan| {
                console_launch_plan
                    .cartridge_rom_file_path()
                    .display()
                    .to_string()
            }),
    );
    selection_summary_lines.extend(launch_plan.render_output_summary_lines());

    selection_summary_lines
}

#[cfg(feature = "gc-wii")]
pub(crate) fn build_active_staged_selection_command_preview(
    active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
    selected_direct_rom_file_paths: &[PathBuf],
    render_output_kind: AppDesktopGbaRenderOutputKind,
) -> Option<AppDesktopMainWindowCommandPreview> {
    match active_staged_selection_source {
        Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => Some(build_selected_repo_command_preview(
            working_directory,
            browse_catalog,
            selected_repo_rom_file_paths,
            render_output_kind,
        )),
        Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => Some(build_selected_direct_rom_file_command_preview(
            working_directory,
            selected_direct_rom_file_paths,
            render_output_kind,
        )),
        None => None,
    }
}

pub(crate) fn build_main_window_command_lines(last_attempted_launch_plan: Option<&AppDesktopGbaLaunchPlan>) -> Vec<AppDesktopMainWindowCommandLine> {
    let Some(last_attempted_launch_plan) = last_attempted_launch_plan else {
        return Vec::new();
    };

    vec![
        AppDesktopMainWindowCommandLine {
            label: "desktop-retry",
            command_line: build_gba_launch_plan_retry_command_line(last_attempted_launch_plan),
        },
        AppDesktopMainWindowCommandLine {
            label: "headless-launch",
            command_line: build_gba_headless_bridge_command_line(last_attempted_launch_plan),
        },
    ]
}

pub(crate) fn show_main_window_command_line(
    ui: &mut egui::Ui,
    context: &egui::Context,
    command_line: &AppDesktopMainWindowCommandLine,
    last_copied_command_label: &mut Option<&'static str>,
) {
    let visuals = ui.visuals().clone();

    Frame::new()
        .fill(visuals.extreme_bg_color)
        .stroke(Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(command_line.label).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Copy").clicked() {
                        context.copy_text(command_line.command_line.clone());
                        *last_copied_command_label = Some(command_line.label);
                    }
                });
            });
            ui.add_space(4.0);
            ui.add(Label::new(RichText::new(&command_line.command_line).monospace()).wrap());
        });
}

pub(crate) fn show_main_window_selection_summary(
    ui: &mut egui::Ui,
    selection_summary_lines: &[String],
) {
    let Some((lead_line, detail_lines)) = selection_summary_lines.split_first() else {
        return;
    };

    let visuals = ui.visuals().clone();

    Frame::new()
        .fill(visuals.faint_bg_color)
        .stroke(Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.label(RichText::new(lead_line).strong());
            ui.add_space(4.0);
            for detail_line in detail_lines {
                ui.add(Label::new(RichText::new(detail_line).color(ui.visuals().text_color())).wrap());
            }
        });
}

#[cfg(feature = "gc-wii")]
pub(crate) fn build_active_command_preview_section_heading(active_staged_selection_source: AppDesktopMainWindowStagedSelectionSource) -> &'static str {
    match active_staged_selection_source {
        AppDesktopMainWindowStagedSelectionSource::RepoSelection => "Game Library",
        AppDesktopMainWindowStagedSelectionSource::PickedFiles => "Picked Files",
    }
}

#[cfg(feature = "gc-wii")]
pub(crate) fn build_active_command_preview_commands_heading(active_staged_selection_source: AppDesktopMainWindowStagedSelectionSource) -> &'static str {
    match active_staged_selection_source {
        AppDesktopMainWindowStagedSelectionSource::RepoSelection => "Commands",
        AppDesktopMainWindowStagedSelectionSource::PickedFiles => "Commands",
    }
}

#[cfg(feature = "gc-wii")]
fn build_single_repo_selection_inspect_command_line(
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
    selected_repo_rom_queries: &[&str],
) -> Option<String> {
    if selected_repo_rom_file_paths.len() != 1 || selected_repo_rom_queries.len() != 1 {
        return None;
    }

    let selected_repo_rom_file_path = &selected_repo_rom_file_paths[0];
    let include_save_file = browse_catalog
        .rom_entries()
        .iter()
        .find(|browse_entry| browse_entry.cartridge_rom_file_path() == selected_repo_rom_file_path)
        .is_some_and(|browse_entry| browse_entry.cartridge_save_file_exists());

    Some(build_repo_gba_cartridge_inspect_command_line(selected_repo_rom_queries[0], include_save_file))
}

#[cfg(feature = "gc-wii")]
fn build_single_direct_selection_inspect_command_line(selected_direct_rom_file_paths: &[PathBuf]) -> Option<String> {
    let [selected_rom_file_path] = selected_direct_rom_file_paths else {
        return None;
    };

    let sibling_save_file_path = selected_rom_file_path.with_extension("sav");
    let existing_save_file_path = sibling_save_file_path
        .is_file()
        .then_some(sibling_save_file_path.as_path());

    Some(build_direct_gba_cartridge_inspect_command_line(selected_rom_file_path, existing_save_file_path))
}

#[cfg(feature = "gc-wii")]
pub(crate) fn show_active_main_window_command_preview_section(
    ui: &mut egui::Ui,
    context: &egui::Context,
    active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
    selected_direct_rom_file_paths: &[PathBuf],
    render_output_kind: AppDesktopGbaRenderOutputKind,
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
        render_output_kind,
    ) else {
        return false;
    };
    if command_preview.selection_summary_lines.is_empty() && command_preview.command_lines.is_empty() && command_preview.preview_message.is_none() {
        return false;
    }

    ui.label(RichText::new(build_active_command_preview_section_heading(active_staged_selection_source)).strong());

    if !command_preview.selection_summary_lines.is_empty() {
        show_main_window_selection_summary(ui, &command_preview.selection_summary_lines);
    }
    if !command_preview.command_lines.is_empty() {
        ui.label(RichText::new(build_active_command_preview_commands_heading(active_staged_selection_source)).strong());
        for command_line in &command_preview.command_lines {
            show_main_window_command_line(ui, context, command_line, last_copied_command_label);
        }
    }
    if let Some(preview_message) = &command_preview.preview_message {
        ui.label(RichText::new(preview_message).color(ui.visuals().text_color()));
    }

    true
}

#[cfg(feature = "gc-wii")]
fn build_launch_plan_for_preview(
    working_directory: &Path,
    selected_rom_file_paths: &[PathBuf],
    render_output_kind: AppDesktopGbaRenderOutputKind,
) -> Result<AppDesktopGbaLaunchPlan, common_errors::DolrusError> {
    match render_output_kind {
        AppDesktopGbaRenderOutputKind::BitmapCapture => {
            build_gba_open_bitmap_launch_plan_with_search_root(working_directory, selected_rom_file_paths, None, None)
        }
        AppDesktopGbaRenderOutputKind::HtmlViewer => build_gba_open_launch_plan_with_search_root(working_directory, selected_rom_file_paths, None, None),
        AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture => {
            build_gba_open_html_and_bitmap_launch_plan_with_search_root(working_directory, selected_rom_file_paths, None, None, None)
        }
    }
}
