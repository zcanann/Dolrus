#[path = "app_desktop_main_window_gc_wii_diagnostics_execution/execution_runner.rs"]
mod execution_runner;
#[path = "app_desktop_main_window_gc_wii_diagnostics_execution/result_data.rs"]
mod result_data;
#[path = "app_desktop_main_window_gc_wii_diagnostics_execution/result_restore.rs"]
mod result_restore;
#[cfg(test)]
#[path = "app_desktop_main_window_gc_wii_diagnostics_execution/test_support.rs"]
mod test_support;

pub(crate) use execution_runner::{execute_gc_wii_disc_diagnostics_for_native_main_window, execute_gc_wii_disc_diagnostics_plan_for_native_main_window};
pub(crate) use result_data::AppDesktopMainWindowGcWiiDiagnosticsResult;
pub(crate) use result_restore::restore_gc_wii_disc_diagnostics_result_from_plan_and_output;
