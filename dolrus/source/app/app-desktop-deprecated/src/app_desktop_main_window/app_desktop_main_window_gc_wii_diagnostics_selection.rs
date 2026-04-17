#[path = "app_desktop_main_window_gc_wii_diagnostics_selection/selection_data.rs"]
mod selection_data;
#[path = "app_desktop_main_window_gc_wii_diagnostics_selection/selection_formatting.rs"]
mod selection_formatting;
#[path = "app_desktop_main_window_gc_wii_diagnostics_selection/selection_persistence.rs"]
mod selection_persistence;
#[cfg(test)]
#[path = "app_desktop_main_window_gc_wii_diagnostics_selection/test_support.rs"]
mod test_support;

pub(super) use selection_data::{
    AppDesktopMainWindowGcWiiDiagnosticsSelection, AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection, DEFAULT_WII_COMMON_KEY_INDEX,
};
pub(super) use selection_formatting::{
    format_gc_wii_capture_address_range, format_gc_wii_capture_limit, format_gc_wii_common_key_bytes, format_gc_wii_common_key_indexes,
    parse_gc_wii_common_key_hex,
};
