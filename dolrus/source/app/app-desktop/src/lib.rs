#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_context;
mod app_desktop_command;
mod app_desktop_command_line;
mod app_desktop_gba_bitmap_capture;
mod app_desktop_gba_bitmap_viewer;
mod app_desktop_gba_browse_catalog;
mod app_desktop_gba_cli_command;
mod app_desktop_gba_failure_report;
mod app_desktop_gba_launch_plan;
mod app_desktop_gba_launch_runner;
mod app_desktop_gba_path_recovery;
mod app_desktop_gba_rom_file_path;
mod app_desktop_gba_viewer_process;
#[cfg(feature = "gc-wii")]
mod app_desktop_gc_wii_browse_catalog;
#[cfg(feature = "gc-wii")]
mod app_desktop_gc_wii_diagnostics_plan;
#[cfg(feature = "gc-wii")]
mod app_desktop_gc_wii_diagnostics_restore;
#[cfg(feature = "gc-wii")]
mod app_desktop_gc_wii_diagnostics_summary;
#[cfg(feature = "gc-wii")]
mod app_desktop_gc_wii_headless_bridge;
#[cfg(feature = "gc-wii")]
mod app_desktop_gc_wii_path_recovery;
mod app_desktop_headless_bridge;
#[cfg(feature = "gc-wii")]
mod app_desktop_main_window_state;
#[cfg(not(feature = "gc-wii"))]
#[path = "app_desktop_main_window_state_gba_only.rs"]
mod app_desktop_main_window_state;
mod app_desktop_output_formatter;
mod app_desktop_repository_root;
mod models;
mod ui;
mod views;

pub use app::show_app_desktop_main_window_in_native_window;
pub use app_desktop_command::{AppDesktopCommand, AppDesktopGbaOpenTarget, format_app_desktop_help_text};
pub(crate) use app_desktop_gba_bitmap_capture::{AppDesktopGbaBitmapCapture, load_gba_bitmap_capture_from_file};
pub use app_desktop_gba_bitmap_viewer::show_gba_bitmap_capture_in_native_viewer;
#[cfg(test)]
pub(crate) use app_desktop_gba_browse_catalog::AppDesktopGbaBrowseEntry;
pub use app_desktop_gba_browse_catalog::{
    AppDesktopGbaBrowseCatalog, load_gba_game_library_browse_catalog, load_gba_game_library_browse_catalog_with_inspection,
};
pub use app_desktop_gba_failure_report::AppDesktopGbaFailureSurfaceSpec;
pub(crate) use app_desktop_gba_launch_plan::AppDesktopGbaConsoleLaunchPlan;
pub use app_desktop_gba_launch_plan::{
    AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind, build_gba_open_bitmap_launch_plan, build_gba_open_html_and_bitmap_launch_plan,
    build_gba_open_launch_plan,
};
pub use app_desktop_gba_launch_runner::{AppDesktopGbaViewerOpenStatus, execute_gba_launch_plan_and_format_output};
pub use app_desktop_gba_rom_file_path::resolve_direct_gba_rom_file_path;
pub use app_desktop_gba_viewer_process::spawn_gba_bitmap_viewer_process;
#[cfg(feature = "gc-wii")]
pub use app_desktop_gc_wii_browse_catalog::{AppDesktopGcWiiBrowseCatalog, AppDesktopGcWiiBrowseEntry, load_gc_wii_game_library_browse_catalog};
#[cfg(feature = "gc-wii")]
pub use app_desktop_gc_wii_diagnostics_plan::{AppDesktopGcWiiDiscDiagnosticsOptions, AppDesktopGcWiiDiscDiagnosticsPlan, build_gc_wii_disc_diagnostics_plan};
#[cfg(feature = "gc-wii")]
pub use app_desktop_gc_wii_diagnostics_restore::load_gc_wii_disc_diagnostics_manifest_for_plan;
#[cfg(feature = "gc-wii")]
pub(crate) use app_desktop_gc_wii_diagnostics_summary::AppDesktopGcWiiDiscDiagnosticsSummary;
#[cfg(feature = "gc-wii")]
pub use app_desktop_gc_wii_diagnostics_summary::{format_gc_wii_disc_diagnostics_execution, load_gc_wii_disc_diagnostics_summary};
#[cfg(feature = "gc-wii")]
pub use app_desktop_gc_wii_headless_bridge::execute_gc_wii_disc_diagnostics_through_headless_bridge;
pub use app_desktop_headless_bridge::execute_gba_launch_plan_through_headless_bridge;
pub use app_desktop_main_window_state::AppDesktopMainWindowState;
pub use app_desktop_output_formatter::format_gba_failure_report;
pub(crate) use app_desktop_output_formatter::format_gba_launch_execution;
pub use views::main_window::app_desktop_capture_view::AppDesktopCaptureView;
pub use views::main_window::app_desktop_game_library_view::AppDesktopGameLibraryView;
#[cfg(feature = "gc-wii")]
pub use views::main_window::app_desktop_gc_wii_diagnostics_view::AppDesktopGcWiiDiagnosticsView;
pub use views::main_window::app_desktop_launch_output_view::AppDesktopLaunchOutputView;
pub use views::main_window::app_desktop_launch_plan_view::AppDesktopLaunchPlanView;
pub use views::main_window::app_desktop_staged_sessions_view::AppDesktopStagedSessionsView;
