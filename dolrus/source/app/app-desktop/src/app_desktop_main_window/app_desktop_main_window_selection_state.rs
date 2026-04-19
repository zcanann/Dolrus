use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::AppDesktopGbaBrowseCatalog;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) enum AppDesktopMainWindowStagedSelectionSource {
    RepoSelection,
    PickedFiles,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowDirectRomSelectionDetails {
    pub(crate) display_title: String,
    pub(crate) primary_detail: String,
    pub(crate) secondary_detail: String,
    pub(crate) trailing_text: String,
    pub(crate) save_file_exists: bool,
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

pub(crate) fn build_direct_rom_file_selection_details(rom_file_path: &Path) -> AppDesktopMainWindowDirectRomSelectionDetails {
    let save_file_path = rom_file_path.with_extension("sav");
    let save_file_exists = save_file_path.is_file();

    AppDesktopMainWindowDirectRomSelectionDetails {
        display_title: rom_file_path
            .file_name()
            .and_then(|file_name| file_name.to_str())
            .unwrap_or("Unnamed ROM")
            .to_owned(),
        primary_detail: format!("ROM: {}", rom_file_path.display()),
        secondary_detail: format!("Save: {} ({})", save_file_path.display(), if save_file_exists { "present" } else { "missing" }),
        trailing_text: if save_file_exists {
            "Save present".to_owned()
        } else {
            "Save missing".to_owned()
        },
        save_file_exists,
    }
}

#[cfg(feature = "gc-wii")]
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
                .map(|browse_entry| browse_entry.cartridge_rom_query())
        })
        .collect()
}

pub(crate) fn resolve_active_staged_selection_source(
    active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    repo_selection_is_staged: bool,
    picked_file_selection_is_staged: bool,
) -> Option<AppDesktopMainWindowStagedSelectionSource> {
    match (repo_selection_is_staged, picked_file_selection_is_staged) {
        (false, false) => None,
        (true, false) => Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
        (false, true) => Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles),
        (true, true) => Some(active_staged_selection_source.unwrap_or(AppDesktopMainWindowStagedSelectionSource::RepoSelection)),
    }
}

pub(crate) fn build_active_staged_selection_rom_file_paths(
    active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    selected_repo_rom_file_paths: &[PathBuf],
    selected_direct_rom_file_paths: &[PathBuf],
) -> Option<Vec<PathBuf>> {
    match active_staged_selection_source {
        Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => Some(selected_repo_rom_file_paths.to_vec()),
        Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => Some(selected_direct_rom_file_paths.to_vec()),
        None => None,
    }
}

pub(crate) fn plural_suffix(item_count: usize) -> &'static str {
    if item_count == 1 { "" } else { "s" }
}
