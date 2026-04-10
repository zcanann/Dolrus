#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Phase 1 migration bridge:
// - the full Squalr crate has been copied into this package directory
// - the current Dolrus desktop functionality still lives in the deprecated crate
// - we re-export that functionality here while features are moved into the copied scaffold
pub use app_desktop_deprecated::*;
