use crate::desktop_shell::{
    desktop_shell_backend::DesktopShellBackend, desktop_shell_runner::run_desktop_shell, desktop_startup_options::DesktopStartupOptions,
};
use crate::models::desktop::desktop_app_state::{DesktopLaunchOptions, MAX_LIVE_GBA_SESSION_MACHINE_COUNT, MIN_LIVE_GBA_SESSION_MACHINE_COUNT};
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
    let mut live_gba_session_machine_count = None;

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
            "--gba-count" | "--gba-machine-count" => {
                let machine_count = argument_iter
                    .next()
                    .ok_or_else(|| anyhow!("Expected a GBA count after {}", argument))?;
                let machine_count = machine_count
                    .parse::<usize>()
                    .map_err(|_| anyhow!("Expected a numeric GBA count after {}", argument))?;
                if !(MIN_LIVE_GBA_SESSION_MACHINE_COUNT..=MAX_LIVE_GBA_SESSION_MACHINE_COUNT).contains(&machine_count) {
                    return Err(anyhow!(
                        "GBA count must be between {} and {}",
                        MIN_LIVE_GBA_SESSION_MACHINE_COUNT,
                        MAX_LIVE_GBA_SESSION_MACHINE_COUNT
                    ));
                }
                live_gba_session_machine_count = Some(machine_count);
            }
            "--help" | "-h" => {
                println!("Usage: app-desktop.exe [--desktop-shell <native|egui>] [--boot <rom-path>] [--gba-count <1-4>]");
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

    startup_options.launch_options = DesktopLaunchOptions {
        auto_boot_rom_path,
        live_gba_session_machine_count,
    };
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
        assert_eq!(startup_options.launch_options.live_gba_session_machine_count, None);
    }

    #[test]
    fn parse_startup_options_accepts_boot_flag() {
        let startup_options = parse_startup_options(vec!["--boot".to_string(), "C:/roms/test.gba".to_string()]).unwrap();

        assert_eq!(startup_options.launch_options.auto_boot_rom_path, Some(PathBuf::from("C:/roms/test.gba")));
    }

    #[test]
    fn parse_startup_options_accepts_explicit_gba_count() {
        let startup_options = parse_startup_options(vec![
            "--boot".to_string(),
            "C:/roms/test.gba".to_string(),
            "--gba-count".to_string(),
            "4".to_string(),
        ])
        .unwrap();

        assert_eq!(startup_options.launch_options.auto_boot_rom_path, Some(PathBuf::from("C:/roms/test.gba")));
        assert_eq!(startup_options.launch_options.live_gba_session_machine_count, Some(4));
    }

    #[test]
    fn parse_startup_options_accepts_single_gba_isolation_count() {
        let startup_options = parse_startup_options(vec!["--gba-count".to_string(), "1".to_string()]).unwrap();

        assert_eq!(startup_options.launch_options.live_gba_session_machine_count, Some(1));
    }

    #[test]
    fn parse_startup_options_rejects_unsupported_gba_count() {
        let startup_options = parse_startup_options(vec!["--gba-count".to_string(), "5".to_string()]);

        assert!(startup_options.is_err());
    }

    #[test]
    fn parse_startup_options_accepts_explicit_shell_backend() {
        let startup_options = parse_startup_options(vec!["--desktop-shell".to_string(), "egui".to_string()]).unwrap();

        assert_eq!(startup_options.shell_backend, DesktopShellBackend::Egui);
    }
}
