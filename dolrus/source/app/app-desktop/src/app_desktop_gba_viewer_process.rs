use std::path::Path;
use std::process::Command;

use common_errors::DolrusError;

use crate::AppDesktopGbaLaunchPlan;

const VIEW_BITMAP_CAPTURE_ARGUMENT: &str = "--view-gba-bitmap-file";

pub fn spawn_gba_bitmap_viewer_process(
    current_executable_path: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
) -> Result<String, DolrusError> {
    let command_arguments = build_gba_bitmap_viewer_process_command_arguments(launch_plan);

    Command::new(current_executable_path)
        .args(&command_arguments)
        .spawn()
        .map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not spawn the native GBA bitmap viewer process '{}' from bitmap capture '{}': {error}",
                current_executable_path.display(),
                launch_plan.bitmap_output_file_path().display(),
            ))
        })?;

    Ok(build_gba_bitmap_viewer_process_command_line(current_executable_path, launch_plan))
}

fn build_gba_bitmap_viewer_process_command_arguments(launch_plan: &AppDesktopGbaLaunchPlan) -> Vec<String> {
    vec![
        VIEW_BITMAP_CAPTURE_ARGUMENT.to_owned(),
        launch_plan.bitmap_output_file_path().display().to_string(),
    ]
}

pub(crate) fn build_gba_bitmap_viewer_process_command_line(
    current_executable_path: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
) -> String {
    let mut command_line_parts = vec![format_command_line_argument(
        &current_executable_path.display().to_string(),
    )];
    command_line_parts.extend(
        build_gba_bitmap_viewer_process_command_arguments(launch_plan)
            .iter()
            .map(|command_argument| format_command_line_argument(command_argument)),
    );
    command_line_parts.join(" ")
}

fn format_command_line_argument(command_argument: &str) -> String {
    if command_argument.is_empty() || command_argument.chars().any(char::is_whitespace) {
        format!("\"{}\"", command_argument.replace('"', "\\\""))
    } else {
        command_argument.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::build_gba_bitmap_viewer_process_command_line;
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

    #[test]
    fn build_gba_bitmap_viewer_process_command_line_quotes_paths_with_spaces() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: "C:/Projects/Dolrus/game_library/gba_bios.bin".into(),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            }],
            bitmap_output_file_path: "C:/Projects/Dolrus/captures/app desktop session.bmp".into(),
        };

        assert_eq!(
            build_gba_bitmap_viewer_process_command_line(Path::new("C:/Projects/Dolrus/dolrus/target/debug/app desktop.exe"), &launch_plan),
            "\"C:/Projects/Dolrus/dolrus/target/debug/app desktop.exe\" --view-gba-bitmap-file \"C:/Projects/Dolrus/captures/app desktop session.bmp\""
        );
    }
}
