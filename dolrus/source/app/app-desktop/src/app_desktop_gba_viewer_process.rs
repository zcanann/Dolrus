use std::path::Path;
use std::process::Command;

use common_errors::DolrusError;

use crate::AppDesktopGbaLaunchPlan;
use crate::app_desktop_command_line::build_command_line_from_tokens;

const VIEW_BITMAP_CAPTURE_ARGUMENT: &str = "--view-gba-bitmap-file";

pub fn spawn_gba_bitmap_viewer_process(
    current_executable_path: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
) -> Result<String, DolrusError> {
    let bitmap_file_path = launch_plan
        .bitmap_output_file_path()
        .ok_or_else(|| DolrusError::new("app-desktop could not spawn the native bitmap viewer because the launch plan does not publish a bitmap capture."))?;

    spawn_gba_bitmap_viewer_process_for_file_path(current_executable_path, bitmap_file_path)
}

pub(crate) fn spawn_gba_bitmap_viewer_process_for_file_path(
    current_executable_path: &Path,
    bitmap_file_path: &Path,
) -> Result<String, DolrusError> {
    let command_arguments = build_gba_bitmap_viewer_process_command_arguments_for_file_path(bitmap_file_path);

    Command::new(current_executable_path)
        .args(&command_arguments)
        .spawn()
        .map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not spawn the native GBA bitmap viewer process '{}' from bitmap capture '{}': {error}",
                current_executable_path.display(),
                bitmap_file_path.display(),
            ))
        })?;

    Ok(build_gba_bitmap_viewer_process_command_line_for_file_path(
        current_executable_path,
        bitmap_file_path,
    ))
}

fn build_gba_bitmap_viewer_process_command_arguments_for_file_path(bitmap_file_path: &Path) -> Vec<String> {
    vec![
        VIEW_BITMAP_CAPTURE_ARGUMENT.to_owned(),
        bitmap_file_path.display().to_string(),
    ]
}

pub(crate) fn build_gba_bitmap_viewer_process_command_line_for_file_path(
    current_executable_path: &Path,
    bitmap_file_path: &Path,
) -> String {
    let current_executable_path = current_executable_path.display().to_string();
    let command_arguments = build_gba_bitmap_viewer_process_command_arguments_for_file_path(bitmap_file_path);
    build_command_line_from_tokens(std::iter::once(current_executable_path.as_str()).chain(command_arguments.iter().map(String::as_str)))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::build_gba_bitmap_viewer_process_command_line_for_file_path;

    #[test]
    fn build_gba_bitmap_viewer_process_command_line_for_file_path_quotes_paths_with_spaces() {
        assert_eq!(
            build_gba_bitmap_viewer_process_command_line_for_file_path(
                Path::new("C:/Projects/Dolrus/dolrus/target/debug/app desktop.exe"),
                Path::new("C:/Projects/Dolrus/captures/app desktop session.bmp"),
            ),
            "\"C:/Projects/Dolrus/dolrus/target/debug/app desktop.exe\" --view-gba-bitmap-file \"C:/Projects/Dolrus/captures/app desktop session.bmp\""
        );
    }
}
