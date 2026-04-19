#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::Result;

pub fn main() -> Result<()> {
    let launch_options = app_desktop::parse_launch_options(std::env::args().skip(1))?;

    app_desktop::run_gui(launch_options)
}
