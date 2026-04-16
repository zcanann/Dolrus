#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_context;
mod models;
mod ui;
mod views;

pub use app::show_app_tas_studio_main_window_in_native_window;
