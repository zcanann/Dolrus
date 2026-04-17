use std::path::{Path, PathBuf};

use super::app_desktop_main_window_gc_wii_path_recovery::{restore_gc_wii_directory_path, restore_gc_wii_file_path};
use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

pub(super) fn gc_wii_diagnostics_plans_match(
    working_directory: &Path,
    current_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    last_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> bool {
    build_gc_wii_diagnostics_plan_difference_labels(working_directory, current_diagnostics_plan, last_diagnostics_plan).is_empty()
}

pub(super) fn build_gc_wii_diagnostics_plan_difference_labels(
    working_directory: &Path,
    current_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    last_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Vec<&'static str> {
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let mut difference_labels = Vec::new();

    if normalize_gc_wii_file_path(current_diagnostics_plan.disc_file_path(), repository_root.as_deref())
        != normalize_gc_wii_file_path(last_diagnostics_plan.disc_file_path(), repository_root.as_deref())
    {
        difference_labels.push("disc");
    }
    if normalize_gc_wii_directory_path(current_diagnostics_plan.diagnostics_directory_path(), repository_root.as_deref())
        != normalize_gc_wii_directory_path(last_diagnostics_plan.diagnostics_directory_path(), repository_root.as_deref())
    {
        difference_labels.push("diagnostics directory");
    }
    if normalize_optional_gc_wii_file_path(current_diagnostics_plan.gamecube_ipl_file_path(), repository_root.as_deref())
        != normalize_optional_gc_wii_file_path(last_diagnostics_plan.gamecube_ipl_file_path(), repository_root.as_deref())
    {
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

fn normalize_gc_wii_file_path(
    file_path: &Path,
    repository_root: Option<&Path>,
) -> PathBuf {
    restore_gc_wii_file_path(Some(file_path.to_path_buf()), repository_root).unwrap_or_else(|| file_path.to_path_buf())
}

fn normalize_optional_gc_wii_file_path(
    file_path: Option<&Path>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    file_path.map(|file_path| normalize_gc_wii_file_path(file_path, repository_root))
}

fn normalize_gc_wii_directory_path(
    directory_path: &Path,
    repository_root: Option<&Path>,
) -> PathBuf {
    restore_gc_wii_directory_path(Some(directory_path.to_path_buf()), repository_root).unwrap_or_else(|| directory_path.to_path_buf())
}
