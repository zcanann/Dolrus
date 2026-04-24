#![feature(portable_simd)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod app;
pub mod app_context;
pub mod desktop_entry;
pub mod desktop_shell;
pub mod models;
pub mod runtime_failure_report;
pub mod ui;
pub mod views;

pub use desktop_entry::{parse_startup_options, run_app_desktop};
