#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::Result;

pub fn main() -> Result<()> {
    app_desktop::runtime_failure_report::install_panic_failure_report_hook();
    if let Err(error) = run_app_desktop_main() {
        let _ = app_desktop::runtime_failure_report::write_process_failure_report(&format!("{error:#}"));
        return Err(error);
    }

    Ok(())
}

fn run_app_desktop_main() -> Result<()> {
    let startup_options = app_desktop::parse_startup_options(std::env::args().skip(1))?;

    app_desktop::run_app_desktop(startup_options)
}
