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
mod app_desktop_gba_rom_file_path;
mod app_desktop_gba_viewer_process;
mod app_desktop_headless_bridge;
mod app_desktop_main_window_state;
mod app_desktop_output_formatter;
mod app_desktop_repository_root;
mod models;
mod ui;
mod views;

pub use app_desktop_command::{AppDesktopCommand, AppDesktopGbaOpenTarget, format_app_desktop_help_text};
pub use app_desktop_gba_bitmap_capture::{AppDesktopGbaBitmapCapture, load_gba_bitmap_capture_from_file};
pub use app_desktop_gba_bitmap_viewer::show_gba_bitmap_capture_in_native_viewer;
pub use app_desktop_gba_browse_catalog::{AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, load_gba_game_library_browse_catalog};
pub use app_desktop_gba_failure_report::AppDesktopGbaFailureSurfaceSpec;
pub use app_desktop_gba_launch_plan::{
    AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind, build_gba_open_bitmap_launch_plan, build_gba_open_launch_plan,
};
pub use app_desktop_gba_launch_runner::{AppDesktopGbaViewerOpenStatus, execute_gba_launch_plan_and_format_output};
pub use app_desktop_gba_rom_file_path::resolve_direct_gba_rom_file_path;
pub use app_desktop_gba_viewer_process::spawn_gba_bitmap_viewer_process;
pub use app_desktop_headless_bridge::execute_gba_launch_plan_through_headless_bridge;
pub use app_desktop_main_window_state::AppDesktopMainWindowState;
pub use app_desktop_output_formatter::{format_gba_failure_report, format_gba_launch_execution};
pub use views::main_window::app_desktop_capture_view::AppDesktopCaptureView;
pub use views::main_window::app_desktop_game_library_view::AppDesktopGameLibraryView;
pub use views::main_window::app_desktop_launch_output_view::AppDesktopLaunchOutputView;
pub use views::main_window::app_desktop_launch_plan_view::AppDesktopLaunchPlanView;
pub use views::main_window::app_desktop_staged_sessions_view::AppDesktopStagedSessionsView;
