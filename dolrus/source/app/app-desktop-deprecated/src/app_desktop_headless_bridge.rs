use std::path::Path;
use std::process::Command;

use common_errors::DolrusError;

use crate::AppDesktopGbaLaunchPlan;
use crate::app_desktop_command_line::build_command_line;

const HEADLESS_BRIDGE_PROGRAM: &str = "cargo";

fn build_gba_headless_bridge_command_arguments(launch_plan: &AppDesktopGbaLaunchPlan) -> Vec<String> {
    let mut command_arguments = vec![
        "run".to_owned(),
        "-q".to_owned(),
        "-p".to_owned(),
        "app-headless".to_owned(),
        "--".to_owned(),
    ];
    command_arguments.extend(launch_plan.to_headless_command_arguments());
    command_arguments
}

pub(crate) fn build_gba_headless_bridge_command_line(launch_plan: &AppDesktopGbaLaunchPlan) -> String {
    let command_arguments = build_gba_headless_bridge_command_arguments(launch_plan);
    build_command_line(HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

pub fn execute_gba_launch_plan_through_headless_bridge(
    working_directory: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
) -> Result<String, DolrusError> {
    execute_gba_launch_plan_through_headless_bridge_with_executor(working_directory, launch_plan, run_command_for_gba_headless_bridge)
}

fn execute_gba_launch_plan_through_headless_bridge_with_executor<CommandExecutor>(
    working_directory: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
    command_executor: CommandExecutor,
) -> Result<String, DolrusError>
where
    CommandExecutor: FnOnce(&Path, &str, &[String]) -> Result<String, DolrusError>,
{
    let command_arguments = build_gba_headless_bridge_command_arguments(launch_plan);
    command_executor(working_directory, HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

fn run_command_for_gba_headless_bridge(
    working_directory: &Path,
    command_program: &str,
    command_arguments: &[String],
) -> Result<String, DolrusError> {
    let command_line = build_command_line(command_program, command_arguments);
    let command_output = Command::new(command_program)
        .args(command_arguments)
        .current_dir(working_directory)
        .output()
        .map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not execute the current GBA headless bridge command '{command_line}' from '{}': {error}",
                working_directory.display(),
            ))
        })?;
    let standard_output = String::from_utf8_lossy(&command_output.stdout)
        .trim()
        .to_owned();
    let standard_error = String::from_utf8_lossy(&command_output.stderr)
        .trim()
        .to_owned();

    if !command_output.status.success() {
        let exit_status = command_output
            .status
            .code()
            .map_or_else(|| "terminated by signal".to_owned(), |status_code| format!("exit code {status_code}"));
        let failure_details = if standard_error.is_empty() {
            if standard_output.is_empty() {
                "no output was captured".to_owned()
            } else {
                format!("stdout: {standard_output}")
            }
        } else if standard_output.is_empty() {
            format!("stderr: {standard_error}")
        } else {
            format!("stderr: {standard_error}; stdout: {standard_output}")
        };

        return Err(DolrusError::new(format!(
            "app-desktop GBA headless bridge command '{command_line}' failed with {exit_status}: {failure_details}",
        )));
    }

    Ok(standard_output)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        build_gba_headless_bridge_command_arguments, build_gba_headless_bridge_command_line, execute_gba_launch_plan_through_headless_bridge_with_executor,
    };
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind};

    #[test]
    fn build_gba_headless_bridge_command_arguments_prefixes_the_current_headless_bridge_invocation() {
        let launch_plan = build_test_launch_plan();

        assert_eq!(
            build_gba_headless_bridge_command_arguments(&launch_plan),
            vec![
                "run".to_owned(),
                "-q".to_owned(),
                "-p".to_owned(),
                "app-headless".to_owned(),
                "--".to_owned(),
                "gba-linked-run".to_owned(),
                "--gba-count".to_owned(),
                "1".to_owned(),
                "--visible-frame-publications".to_owned(),
                "1".to_owned(),
                "--render-html-file".to_owned(),
                "C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
                "--bios-file".to_owned(),
                "0=C:/Projects/Dolrus/game_library/gba_bios.bin".to_owned(),
                "--cartridge-rom-file".to_owned(),
                "0=C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
                "--cartridge-save-file".to_owned(),
                "0=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".to_owned(),
                "--cartridge-save-output-file".to_owned(),
                "0=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".to_owned(),
            ]
        );
    }

    #[test]
    fn build_gba_headless_bridge_command_line_formats_a_copyable_cargo_command() {
        let launch_plan = build_test_launch_plan();

        assert_eq!(
            build_gba_headless_bridge_command_line(&launch_plan),
            "cargo run -q -p app-headless -- gba-linked-run --gba-count 1 --visible-frame-publications 1 --render-html-file C:/Projects/Dolrus/captures/app-desktop-gba-session.html --bios-file 0=C:/Projects/Dolrus/game_library/gba_bios.bin --cartridge-rom-file \"0=C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" --cartridge-save-file \"0=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav\" --cartridge-save-output-file \"0=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav\""
        );
    }

    #[test]
    fn build_gba_headless_bridge_command_line_quotes_paths_with_spaces() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some("C:/Projects/Dolrus/game_library/gba bios.bin".into()),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Mario & Luigi.gba".into(),
                cartridge_save_file_path: Some("C:/Projects/Dolrus/game_library/gba/Mario & Luigi.sav".into()),
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Mario & Luigi.sav".into(),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: "C:/Projects/Dolrus/captures/app desktop session.bmp".into(),
            bitmap_output_file_path: None,
        };

        assert_eq!(
            build_gba_headless_bridge_command_line(&launch_plan),
            "cargo run -q -p app-headless -- gba-linked-run --gba-count 1 --visible-frame-publications 1 --render-bitmap-file \"C:/Projects/Dolrus/captures/app desktop session.bmp\" --bios-file \"0=C:/Projects/Dolrus/game_library/gba bios.bin\" --cartridge-rom-file \"0=C:/Projects/Dolrus/game_library/gba/Mario & Luigi.gba\" --cartridge-save-file \"0=C:/Projects/Dolrus/game_library/gba/Mario & Luigi.sav\" --cartridge-save-output-file \"0=C:/Projects/Dolrus/game_library/gba/Mario & Luigi.sav\""
        );
    }

    #[test]
    fn execute_gba_launch_plan_through_headless_bridge_passes_the_expected_command_to_the_executor() {
        let launch_plan = build_test_launch_plan();

        let headless_output = execute_gba_launch_plan_through_headless_bridge_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &launch_plan,
            |working_directory, command_program, command_arguments| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(command_program, "cargo");
                assert_eq!(command_arguments[0], "run");
                assert_eq!(command_arguments[3], "app-headless");
                assert_eq!(command_arguments[5], "gba-linked-run");
                Ok("Published frames: 1.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(headless_output, "Published frames: 1.");
    }

    fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some("C:/Projects/Dolrus/game_library/gba_bios.bin".into()),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_file_path: Some("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into()),
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            render_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.html".into(),
            bitmap_output_file_path: None,
        }
    }

    #[test]
    fn build_gba_headless_bridge_command_arguments_omit_bios_media_for_skip_bios_launches() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: None,
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
            bitmap_output_file_path: None,
        };

        assert_eq!(
            build_gba_headless_bridge_command_arguments(&launch_plan),
            vec![
                "run".to_owned(),
                "-q".to_owned(),
                "-p".to_owned(),
                "app-headless".to_owned(),
                "--".to_owned(),
                "gba-linked-run".to_owned(),
                "--gba-count".to_owned(),
                "1".to_owned(),
                "--visible-frame-publications".to_owned(),
                "1".to_owned(),
                "--render-bitmap-file".to_owned(),
                "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
                "--cartridge-rom-file".to_owned(),
                "0=C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
                "--cartridge-save-output-file".to_owned(),
                "0=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".to_owned(),
            ]
        );
    }

    #[test]
    fn build_gba_headless_bridge_command_line_omits_bios_media_for_skip_bios_launches() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: None,
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Mario & Luigi.gba".into(),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Mario & Luigi.sav".into(),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: "C:/Projects/Dolrus/captures/app desktop session.bmp".into(),
            bitmap_output_file_path: None,
        };

        assert_eq!(
            build_gba_headless_bridge_command_line(&launch_plan),
            "cargo run -q -p app-headless -- gba-linked-run --gba-count 1 --visible-frame-publications 1 --render-bitmap-file \"C:/Projects/Dolrus/captures/app desktop session.bmp\" --cartridge-rom-file \"0=C:/Projects/Dolrus/game_library/gba/Mario & Luigi.gba\" --cartridge-save-output-file \"0=C:/Projects/Dolrus/game_library/gba/Mario & Luigi.sav\""
        );
    }
}
