#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::Result;

pub fn main() -> Result<()> {
    let startup_options = app_desktop::parse_startup_options(std::env::args().skip(1))?;

    app_desktop::run_app_desktop(startup_options)
}
