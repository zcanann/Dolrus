#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_context;
mod models;
mod ui;
mod views;

pub use app::show_app_desktop_main_window_in_native_window;
pub use app_desktop_deprecated::app_desktop_main_window_state::AppDesktopMainWindowState;
pub use app_desktop_deprecated::views::main_window::app_desktop_capture_view::AppDesktopCaptureView;
pub use app_desktop_deprecated::views::main_window::app_desktop_game_library_view::AppDesktopGameLibraryView;
pub use app_desktop_deprecated::views::main_window::app_desktop_launch_output_view::AppDesktopLaunchOutputView;
pub use app_desktop_deprecated::views::main_window::app_desktop_launch_plan_view::AppDesktopLaunchPlanView;
pub use app_desktop_deprecated::views::main_window::app_desktop_staged_sessions_view::AppDesktopStagedSessionsView;
pub use app_desktop_deprecated::{
    AppDesktopCommand, AppDesktopGbaBitmapCapture, AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan,
    AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaOpenTarget, AppDesktopGbaRenderOutputKind, AppDesktopGbaViewerOpenStatus,
    build_gba_open_bitmap_launch_plan, build_gba_open_launch_plan, execute_gba_launch_plan_and_format_output, execute_gba_launch_plan_through_headless_bridge,
    format_app_desktop_help_text, format_gba_failure_report, format_gba_launch_execution, load_gba_bitmap_capture_from_file,
    load_gba_game_library_browse_catalog, resolve_direct_gba_rom_file_path, show_gba_bitmap_capture_in_native_viewer, spawn_gba_bitmap_viewer_process,
};
