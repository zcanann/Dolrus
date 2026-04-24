use crate::desktop_shell::desktop_shell_backend::DesktopShellBackend;
use crate::models::desktop::desktop_app_state::DesktopLaunchOptions;

#[derive(Clone, Debug)]
pub struct DesktopStartupOptions {
    pub shell_backend: DesktopShellBackend,
    pub launch_options: DesktopLaunchOptions,
}

impl Default for DesktopStartupOptions {
    fn default() -> Self {
        Self {
            shell_backend: DesktopShellBackend::default(),
            launch_options: DesktopLaunchOptions::default(),
        }
    }
}
