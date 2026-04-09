use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::AppDesktopGbaBrowseCatalog;

use super::app_desktop_gba_browse_shell_launch_execution::AppDesktopGbaBrowseShellLaunchResult;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) enum AppDesktopGbaBrowseShellStagedSelectionSource {
    RepoSelection,
    PickedFiles,
}

pub(crate) fn build_selected_repo_rom_file_paths(selected_repo_rom_file_paths: &[PathBuf]) -> Vec<PathBuf> {
    selected_repo_rom_file_paths.to_vec()
}

pub(crate) fn retain_selected_repo_rom_file_paths_in_catalog(
    selected_repo_rom_file_paths: &mut Vec<PathBuf>,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
) {
    let current_catalog_rom_file_paths = browse_catalog
        .rom_entries()
        .iter()
        .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
        .collect::<Vec<_>>();
    selected_repo_rom_file_paths.retain(|selected_rom_file_path| current_catalog_rom_file_paths.contains(selected_rom_file_path));
}

pub(crate) fn retain_existing_direct_rom_file_paths(selected_direct_rom_file_paths: &mut Vec<PathBuf>) {
    selected_direct_rom_file_paths.retain(|selected_rom_file_path| selected_rom_file_path.is_file());
}

pub(crate) fn build_selected_repo_rom_queries<'browse_catalog>(
    browse_catalog: &'browse_catalog AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &[PathBuf],
) -> Vec<&'browse_catalog str> {
    selected_repo_rom_file_paths
        .iter()
        .filter_map(|selected_rom_file_path| {
            browse_catalog
                .rom_entries()
                .iter()
                .find(|browse_entry| browse_entry.cartridge_rom_file_path() == selected_rom_file_path.as_path())
                .map(|browse_entry| browse_entry.cartridge_rom_file_name())
        })
        .collect()
}

pub(crate) fn build_browse_shell_status_line(
    launch_in_progress: bool,
    last_launch_result: Option<&AppDesktopGbaBrowseShellLaunchResult>,
    last_error_message: Option<&str>,
) -> String {
    if launch_in_progress {
        return "Launching the selected GBA session through app-headless...".to_owned();
    }

    if let Some(error_message) = last_error_message {
        return format!("Last error: {error_message}");
    }

    if let Some(last_launch_result) = last_launch_result {
        return format!(
            "Showing {} x {} pixels from '{}'.",
            last_launch_result.bitmap_capture.width(),
            last_launch_result.bitmap_capture.height(),
            last_launch_result.bitmap_capture.file_path().display()
        );
    }

    "Select repo ROMs or pick ROM files to launch a GBA session.".to_owned()
}

pub(crate) fn resolve_active_staged_selection_source(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    repo_selection_is_staged: bool,
    picked_file_selection_is_staged: bool,
) -> Option<AppDesktopGbaBrowseShellStagedSelectionSource> {
    match (repo_selection_is_staged, picked_file_selection_is_staged) {
        (false, false) => None,
        (true, false) => Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
        (false, true) => Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        (true, true) => Some(active_staged_selection_source.unwrap_or(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)),
    }
}

pub(crate) fn build_active_staged_selection_toolbar_label(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>
) -> &'static str {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => "Active staged: repo selection",
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => "Active staged: picked-file selection",
        None => "Active staged: none",
    }
}

pub(crate) fn build_launch_button_label(
    launch_source: AppDesktopGbaBrowseShellStagedSelectionSource,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
) -> &'static str {
    match (launch_source, active_staged_selection_source) {
        (AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection, Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)) => {
            "Open Selected (Active)"
        }
        (AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection, _) => "Open Selected",
        (AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles, Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)) => {
            "Open Picked Files (Active)"
        }
        (AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles, _) => "Open Picked Files",
    }
}

pub(crate) fn build_open_active_staged_selection_button_label(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>
) -> &'static str {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => "Open Active Repo Selection",
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => "Open Active Picked Files",
        None => "Open Active Selection",
    }
}

pub(crate) fn should_show_make_active_button(
    launch_source: AppDesktopGbaBrowseShellStagedSelectionSource,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    repo_selection_is_staged: bool,
    picked_file_selection_is_staged: bool,
) -> bool {
    if !repo_selection_is_staged || !picked_file_selection_is_staged {
        return false;
    }

    active_staged_selection_source != Some(launch_source)
}

pub(crate) fn build_active_staged_selection_summary_line(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    selected_repo_rom_count: usize,
    selected_direct_rom_file_count: usize,
) -> String {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => format!(
            "Active launch target: repo selection in its current console order ({} GBA console{}).",
            selected_repo_rom_count,
            plural_suffix(selected_repo_rom_count),
        ),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => format!(
            "Active launch target: picked-file selection in its current console order ({} GBA console{}).",
            selected_direct_rom_file_count,
            plural_suffix(selected_direct_rom_file_count),
        ),
        None => "Stage repo ROMs or picked files to enable one-click active launch.".to_owned(),
    }
}

pub(crate) fn build_active_staged_selection_rom_file_paths(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    selected_repo_rom_file_paths: &[PathBuf],
    selected_direct_rom_file_paths: &[PathBuf],
) -> Option<Vec<PathBuf>> {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => Some(build_selected_repo_rom_file_paths(selected_repo_rom_file_paths)),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => Some(selected_direct_rom_file_paths.to_vec()),
        None => None,
    }
}

pub(crate) fn build_staged_selection_activity_lines(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    selected_repo_rom_count: usize,
    selected_direct_rom_file_count: usize,
) -> Vec<String> {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => vec![
            format!(
                "Active staged source: repo selection ({} GBA console{}).",
                selected_repo_rom_count,
                plural_suffix(selected_repo_rom_count),
            ),
            format!(
                "Use '{}' to launch the active repo selection.",
                build_launch_button_label(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection, active_staged_selection_source,)
            ),
        ],
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => vec![
            format!(
                "Active staged source: picked-file selection ({} GBA console{}).",
                selected_direct_rom_file_count,
                plural_suffix(selected_direct_rom_file_count),
            ),
            format!(
                "Use '{}' to launch the active picked-file selection.",
                build_launch_button_label(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles, active_staged_selection_source,)
            ),
        ],
        None => vec![
            "No GBA selection is currently staged for launch.".to_owned(),
            "Select repo ROMs or pick ROM files to prepare a launch.".to_owned(),
        ],
    }
}

pub(crate) fn plural_suffix(item_count: usize) -> &'static str {
    if item_count == 1 { "" } else { "s" }
}
