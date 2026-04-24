use crate::desktop_shell::{
    desktop_shell_backend::DesktopShellBackend, desktop_startup_options::DesktopStartupOptions, egui_desktop_shell::run_egui_desktop_shell,
    native_desktop_shell::run_native_desktop_shell,
};
use anyhow::Result;

pub fn run_desktop_shell(
    app_title: &str,
    startup_options: DesktopStartupOptions,
) -> Result<()> {
    match startup_options.shell_backend {
        DesktopShellBackend::Native => run_native_desktop_shell(app_title, startup_options.launch_options),
        DesktopShellBackend::Egui => run_egui_desktop_shell(app_title, startup_options.launch_options),
    }
}
