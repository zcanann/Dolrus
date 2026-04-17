#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_context;
mod models;
mod ui;
mod views;

pub use app::show_app_desktop_main_window_in_native_window;
pub use app_desktop_deprecated::{
    AppDesktopCommand, AppDesktopGbaBitmapCapture, AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan,
    AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaOpenTarget, AppDesktopGbaRenderOutputKind, AppDesktopGbaViewerOpenStatus,
    AppDesktopGcWiiDiscDiagnosticsOptions, AppDesktopGcWiiDiscDiagnosticsPlan, AppDesktopGcWiiDiscDiagnosticsSummary, build_gba_open_bitmap_launch_plan,
    build_gba_open_html_and_bitmap_launch_plan, build_gba_open_launch_plan, build_gc_wii_disc_diagnostics_plan, execute_gba_launch_plan_and_format_output,
    execute_gba_launch_plan_through_headless_bridge, execute_gc_wii_disc_diagnostics_through_headless_bridge, format_app_desktop_help_text,
    format_gba_failure_report, format_gba_launch_execution, format_gc_wii_disc_diagnostics_execution, load_gba_bitmap_capture_from_file,
    load_gba_game_library_browse_catalog, load_gc_wii_disc_diagnostics_manifest_for_plan, load_gc_wii_disc_diagnostics_summary,
    resolve_direct_gba_rom_file_path, show_gba_bitmap_capture_in_native_viewer, spawn_gba_bitmap_viewer_process,
};
