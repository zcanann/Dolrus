use crate::desktop_shell::{
    desktop_shell_backend::DesktopShellBackend, desktop_shell_runner::run_desktop_shell, desktop_startup_options::DesktopStartupOptions,
};
use crate::models::desktop::desktop_app_state::DesktopLaunchOptions;
use anyhow::{Result, anyhow};
use std::path::PathBuf;

pub fn run_app_desktop(startup_options: DesktopStartupOptions) -> Result<()> {
    let _ = env_logger::builder().format_timestamp(None).try_init();
    run_desktop_shell("Dolrus", startup_options)
}

pub fn parse_startup_options(arguments: impl IntoIterator<Item = String>) -> Result<DesktopStartupOptions> {
    let mut argument_iter = arguments.into_iter();
    let mut startup_options = DesktopStartupOptions::default();
    let mut auto_boot_rom_path = None;

    while let Some(argument) = argument_iter.next() {
        match argument.as_str() {
            "--desktop-shell" => {
                let shell_name = argument_iter
                    .next()
                    .ok_or_else(|| anyhow!("Expected a shell backend after --desktop-shell"))?;
                startup_options.shell_backend =
                    DesktopShellBackend::parse(&shell_name).ok_or_else(|| anyhow!("Unexpected desktop shell backend: {}", shell_name))?;
            }
            "--desktop-shell-egui" => {
                startup_options.shell_backend = DesktopShellBackend::Egui;
            }
            "--desktop-shell-native" => {
                startup_options.shell_backend = DesktopShellBackend::Native;
            }
            "--boot" | "--game" => {
                let rom_path = argument_iter
                    .next()
                    .ok_or_else(|| anyhow!("Expected a ROM path after {}", argument))?;
                auto_boot_rom_path = Some(PathBuf::from(rom_path));
            }
            "--help" | "-h" => {
                println!("Usage: app-desktop.exe [--desktop-shell <native|egui>] [--boot <rom-path>]");
                println!("       app-desktop.exe [--desktop-shell-native|--desktop-shell-egui] [<rom-path>]");
            }
            _ if auto_boot_rom_path.is_none() => {
                auto_boot_rom_path = Some(PathBuf::from(argument));
            }
            _ => {
                return Err(anyhow!("Unexpected desktop argument: {}", argument));
            }
        }
    }

    startup_options.launch_options = DesktopLaunchOptions { auto_boot_rom_path };
    Ok(startup_options)
}

#[cfg(test)]
mod tests {
    use super::parse_startup_options;
    use crate::desktop_shell::desktop_shell_backend::DesktopShellBackend;
    use std::path::PathBuf;

    #[test]
    fn parse_startup_options_accepts_positional_rom_path() {
        let startup_options = parse_startup_options(vec!["game_library/gba/test.gba".to_string()]).unwrap();

        assert_eq!(
            startup_options.launch_options.auto_boot_rom_path,
            Some(PathBuf::from("game_library/gba/test.gba"))
        );
    }

    #[test]
    fn parse_startup_options_accepts_boot_flag() {
        let startup_options = parse_startup_options(vec!["--boot".to_string(), "C:/roms/test.gba".to_string()]).unwrap();

        assert_eq!(startup_options.launch_options.auto_boot_rom_path, Some(PathBuf::from("C:/roms/test.gba")));
    }

    #[test]
    fn parse_startup_options_accepts_explicit_shell_backend() {
        let startup_options = parse_startup_options(vec!["--desktop-shell".to_string(), "egui".to_string()]).unwrap();

        assert_eq!(startup_options.shell_backend, DesktopShellBackend::Egui);
    }
}
