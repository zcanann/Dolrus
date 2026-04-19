use std::path::Path;

#[cfg(feature = "gc-wii")]
use std::path::PathBuf;

use crate::AppDesktopGbaLaunchPlan;
use crate::app_desktop_command_line::build_command_line_from_tokens;

pub fn build_app_desktop_cargo_command_line(arguments: &[String]) -> String {
    build_app_desktop_cargo_command_line_from_tokens(arguments.iter().map(String::as_str))
}

pub fn build_repo_gba_open_command_line(rom_query: &str) -> String {
    build_app_desktop_cargo_command_line_from_tokens(["--open-game-library-gba-rom", rom_query].into_iter())
}

pub fn build_repo_gba_multi_open_command_line(rom_queries: &[&str]) -> String {
    let mut command_arguments = Vec::with_capacity(rom_queries.len() * 2);
    for rom_query in rom_queries {
        command_arguments.push("--open-game-library-gba-rom");
        command_arguments.push(*rom_query);
    }

    build_app_desktop_cargo_command_line_from_tokens(command_arguments.into_iter())
}

#[cfg(feature = "gc-wii")]
pub fn build_direct_gba_multi_open_command_line(rom_file_paths: &[PathBuf]) -> String {
    let mut command_arguments = Vec::with_capacity(rom_file_paths.len() * 2);
    for rom_file_path in rom_file_paths {
        command_arguments.push("--open-gba-rom-file".to_owned());
        command_arguments.push(rom_file_path.display().to_string());
    }

    build_app_desktop_cargo_command_line(&command_arguments)
}

pub fn build_repo_gba_cartridge_inspect_command_line(
    rom_query: &str,
    include_save_file: bool,
) -> String {
    let mut command_arguments = vec![
        "gba-cartridge-inspect".to_owned(),
        "--game-library-gba-rom".to_owned(),
        rom_query.to_owned(),
    ];
    if include_save_file {
        command_arguments.push("--game-library-gba-save".to_owned());
    }

    build_app_headless_cargo_command_line(&command_arguments)
}

pub fn build_direct_gba_cartridge_inspect_command_line(
    rom_file_path: &std::path::Path,
    save_file_path: Option<&std::path::Path>,
) -> String {
    let mut command_arguments = vec![
        "gba-cartridge-inspect".to_owned(),
        "--cartridge-rom-file".to_owned(),
        rom_file_path.display().to_string(),
    ];
    if let Some(save_file_path) = save_file_path {
        command_arguments.push("--cartridge-save-file".to_owned());
        command_arguments.push(save_file_path.display().to_string());
    }

    build_app_headless_cargo_command_line(&command_arguments)
}

pub(crate) fn build_gba_launch_plan_retry_command_line(launch_plan: &AppDesktopGbaLaunchPlan) -> String {
    let mut command_arguments = Vec::with_capacity(launch_plan.console_launch_plans().len() * 2 + 2);
    for console_launch_plan in launch_plan.console_launch_plans() {
        command_arguments.push("--open-gba-rom-file".to_owned());
        command_arguments.push(
            console_launch_plan
                .cartridge_rom_file_path()
                .display()
                .to_string(),
        );
    }
    if launch_plan_uses_repo_gba_bios(launch_plan) {
        command_arguments.push("--use-repo-gba-bios".to_owned());
    }
    if let Some(html_viewer_output_file_path) = launch_plan.html_viewer_output_file_path() {
        command_arguments.push("--render-html-file".to_owned());
        command_arguments.push(html_viewer_output_file_path.display().to_string());
    }
    if let Some(bitmap_output_file_path) = launch_plan.bitmap_output_file_path() {
        command_arguments.push("--render-bitmap-file".to_owned());
        command_arguments.push(bitmap_output_file_path.display().to_string());
    }

    build_app_desktop_cargo_command_line(&command_arguments)
}

fn launch_plan_uses_repo_gba_bios(launch_plan: &AppDesktopGbaLaunchPlan) -> bool {
    let mut found_repo_bios = false;

    for console_launch_plan in launch_plan.console_launch_plans() {
        let Some(bios_file_path) = console_launch_plan.bios_file_path() else {
            return false;
        };

        if !is_repo_gba_bios_file_path(bios_file_path) {
            return false;
        }

        found_repo_bios = true;
    }

    found_repo_bios
}

fn is_repo_gba_bios_file_path(bios_file_path: &Path) -> bool {
    bios_file_path
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .is_some_and(|file_name| file_name == "gba_bios.bin")
        && bios_file_path
            .parent()
            .and_then(|parent_directory| parent_directory.file_name())
            .and_then(|directory_name| directory_name.to_str())
            .is_some_and(|directory_name| directory_name == "game_library")
}

fn build_app_desktop_cargo_command_line_from_tokens<'command_line, CommandLineTokens>(arguments: CommandLineTokens) -> String
where
    CommandLineTokens: IntoIterator<Item = &'command_line str>,
{
    build_command_line_from_tokens(
        ["cargo", "run", "-q", "-p", "app-desktop", "--"]
            .into_iter()
            .chain(arguments),
    )
}

fn build_app_headless_cargo_command_line(arguments: &[String]) -> String {
    build_command_line_from_tokens(
        ["cargo", "run", "-q", "-p", "app-headless", "--"]
            .into_iter()
            .chain(arguments.iter().map(String::as_str)),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    #[cfg(feature = "gc-wii")]
    use super::build_direct_gba_multi_open_command_line;
    use super::{
        build_app_desktop_cargo_command_line, build_direct_gba_cartridge_inspect_command_line, build_gba_launch_plan_retry_command_line,
        build_repo_gba_cartridge_inspect_command_line, build_repo_gba_multi_open_command_line, build_repo_gba_open_command_line,
    };
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind};

    #[test]
    fn build_app_desktop_cargo_command_line_quotes_values_with_spaces() {
        let command_line = build_app_desktop_cargo_command_line(&[
            "--open-gba-rom-file".to_owned(),
            "C:\\roms\\Mario & Luigi.gba".to_owned(),
        ]);

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:\\roms\\Mario & Luigi.gba\""
        );
    }

    #[test]
    fn build_repo_gba_open_command_line_uses_the_exact_repo_file_name_query() {
        let command_line = build_repo_gba_open_command_line("Golden Sun.gba");

        assert_eq!(command_line, "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"");
    }

    #[test]
    fn build_repo_gba_multi_open_command_line_repeats_the_open_flag_for_each_console() {
        let command_line = build_repo_gba_multi_open_command_line(&["Golden Sun.gba", "Metroid Fusion.gba"]);

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\" --open-game-library-gba-rom \"Metroid Fusion.gba\""
        );
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn build_direct_gba_multi_open_command_line_repeats_exact_file_paths_for_each_console() {
        let first_rom_file_path = PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba");
        let second_rom_file_path = PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba");
        let command_line = build_direct_gba_multi_open_command_line(&[first_rom_file_path.clone(), second_rom_file_path.clone()]);

        assert_eq!(
            command_line,
            format!(
                "cargo run -q -p app-desktop -- --open-gba-rom-file \"{}\" --open-gba-rom-file \"{}\"",
                first_rom_file_path.display(),
                second_rom_file_path.display()
            )
        );
    }

    #[test]
    fn build_repo_gba_cartridge_inspect_command_line_can_include_the_repo_save_flag() {
        let command_line = build_repo_gba_cartridge_inspect_command_line("Golden Sun.gba", true);

        assert_eq!(
            command_line,
            "cargo run -q -p app-headless -- gba-cartridge-inspect --game-library-gba-rom \"Golden Sun.gba\" --game-library-gba-save"
        );
    }

    #[test]
    fn build_direct_gba_cartridge_inspect_command_line_quotes_shell_sensitive_media_paths() {
        let command_line = build_direct_gba_cartridge_inspect_command_line(
            std::path::Path::new("C:/Projects/Dolrus/roms/Mario & Luigi.gba"),
            Some(std::path::Path::new("C:/Projects/Dolrus/roms/Mario & Luigi.sav")),
        );

        assert_eq!(
            command_line,
            "cargo run -q -p app-headless -- gba-cartridge-inspect --cartridge-rom-file \"C:/Projects/Dolrus/roms/Mario & Luigi.gba\" --cartridge-save-file \"C:/Projects/Dolrus/roms/Mario & Luigi.sav\""
        );
    }

    #[test]
    fn build_gba_launch_plan_retry_command_line_replays_exact_rom_paths_and_bitmap_output() {
        let command_line = build_gba_launch_plan_retry_command_line(&AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![
                AppDesktopGbaConsoleLaunchPlan {
                    console_index: 0,
                    bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav")),
                    cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                },
                AppDesktopGbaConsoleLaunchPlan {
                    console_index: 1,
                    bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
                    cartridge_save_file_path: None,
                    cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.sav"),
                },
            ],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            bitmap_output_file_path: None,
        });

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" --open-gba-rom-file \"C:/Projects/Dolrus/external-roms/Metroid Fusion.gba\" --use-repo-gba-bios --render-html-file C:/Projects/Dolrus/captures/app-desktop-gba-session.html"
        );
    }

    #[test]
    fn build_gba_launch_plan_retry_command_line_quotes_shell_sensitive_retry_paths() {
        let command_line = build_gba_launch_plan_retry_command_line(&AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba bios.bin")),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/roms/Mario & Luigi.gba"),
                cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/roms/Mario & Luigi.sav")),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/roms/Mario & Luigi.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app desktop session.bmp"),
            bitmap_output_file_path: None,
        });

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/roms/Mario & Luigi.gba\" --render-bitmap-file \"C:/Projects/Dolrus/captures/app desktop session.bmp\""
        );
    }

    #[test]
    fn build_gba_launch_plan_retry_command_line_includes_combined_html_and_bitmap_outputs() {
        let command_line = build_gba_launch_plan_retry_command_line(&AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav")),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            bitmap_output_file_path: Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp")),
        });

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" --use-repo-gba-bios --render-html-file C:/Projects/Dolrus/captures/app-desktop-gba-session.html --render-bitmap-file C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"
        );
    }

    #[test]
    fn build_gba_launch_plan_retry_command_line_keeps_skip_bios_launches_on_the_default_path() {
        let command_line = build_gba_launch_plan_retry_command_line(&AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: None,
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
            bitmap_output_file_path: None,
        });

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" --render-bitmap-file C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"
        );
    }
}
