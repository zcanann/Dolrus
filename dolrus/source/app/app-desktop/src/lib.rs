#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod app;
pub mod app_context;
pub mod models;
pub mod ui;
pub mod views;

use anyhow::{Result, anyhow};
use app::App;
use crate::models::desktop::desktop_app_state::DesktopLaunchOptions;
use eframe::NativeOptions;
use eframe::egui::{IconData, ViewportBuilder};
use std::path::PathBuf;

static ICON_APP: &[u8] = include_bytes!("../images/app/app_icon.png");
static APP_NAME: &str = "Dolrus";

pub fn run_gui(launch_options: DesktopLaunchOptions) -> Result<()> {
    let _ = env_logger::builder().format_timestamp(None).try_init();
    let native_options = create_native_options();

    eframe::run_native(
        APP_NAME,
        native_options,
        Box::new(move |creation_context| {
            Ok(Box::new(App::new(
                &creation_context.egui_ctx,
                APP_NAME.to_string(),
                launch_options.clone(),
            )))
        }),
    )
    .map_err(|error| anyhow!(error.to_string()))?;

    Ok(())
}

pub fn parse_launch_options(arguments: impl IntoIterator<Item = String>) -> Result<DesktopLaunchOptions> {
    let mut argument_iter = arguments.into_iter();
    let mut auto_boot_rom_path = None;

    while let Some(argument) = argument_iter.next() {
        match argument.as_str() {
            "--boot" | "--game" => {
                let rom_path = argument_iter
                    .next()
                    .ok_or_else(|| anyhow!("Expected a ROM path after {}", argument))?;
                auto_boot_rom_path = Some(PathBuf::from(rom_path));
            }
            "--help" | "-h" => {
                println!("Usage: app-desktop.exe [--boot <rom-path>]");
                println!("       app-desktop.exe [<rom-path>]");
            }
            _ if auto_boot_rom_path.is_none() => {
                auto_boot_rom_path = Some(PathBuf::from(argument));
            }
            _ => {
                return Err(anyhow!("Unexpected desktop argument: {}", argument));
            }
        }
    }

    Ok(DesktopLaunchOptions { auto_boot_rom_path })
}

fn create_native_options() -> NativeOptions {
    let app_icon = image::load_from_memory(ICON_APP)
        .unwrap_or_default()
        .into_rgba8();
    let icon_width = app_icon.width();
    let icon_height = app_icon.height();

    let viewport_builder = ViewportBuilder::default()
        .with_icon(IconData {
            rgba: app_icon.into_raw(),
            width: icon_width,
            height: icon_height,
        })
        .with_inner_size([1280.0, 840.0])
        .with_min_inner_size([512.0, 256.0]);

    #[cfg(not(target_os = "android"))]
    let viewport_builder = viewport_builder.with_decorations(false).with_transparent(true);

    NativeOptions {
        viewport: viewport_builder,
        ..NativeOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::parse_launch_options;
    use std::path::PathBuf;

    #[test]
    fn parse_launch_options_accepts_positional_rom_path() {
        let launch_options = parse_launch_options(vec!["game_library/gba/test.gba".to_string()]).unwrap();

        assert_eq!(
            launch_options.auto_boot_rom_path,
            Some(PathBuf::from("game_library/gba/test.gba"))
        );
    }

    #[test]
    fn parse_launch_options_accepts_boot_flag() {
        let launch_options =
            parse_launch_options(vec!["--boot".to_string(), "C:/roms/test.gba".to_string()]).unwrap();

        assert_eq!(
            launch_options.auto_boot_rom_path,
            Some(PathBuf::from("C:/roms/test.gba"))
        );
    }
}
