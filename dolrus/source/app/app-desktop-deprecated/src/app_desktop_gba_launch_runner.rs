use std::path::Path;

use common_errors::DolrusError;

use crate::{AppDesktopGbaLaunchPlan, format_gba_launch_execution};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppDesktopGbaViewerSpawnStatus {
    Spawned { command_line: String },
    Failed { failure_message: String },
}

pub fn execute_gba_launch_plan_and_format_output<HeadlessBridgeExecutor, BitmapViewerProcessSpawner>(
    working_directory: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
    headless_bridge_executor: HeadlessBridgeExecutor,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
) -> Result<String, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
{
    let headless_output = headless_bridge_executor(working_directory, launch_plan)?;
    let viewer_spawn_status = match bitmap_viewer_process_spawner(launch_plan) {
        Ok(command_line) => AppDesktopGbaViewerSpawnStatus::Spawned { command_line },
        Err(error) => AppDesktopGbaViewerSpawnStatus::Failed {
            failure_message: error.message().to_owned(),
        },
    };

    Ok(format_gba_launch_execution(launch_plan, &headless_output, &viewer_spawn_status))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use common_errors::DolrusError;

    use super::execute_gba_launch_plan_and_format_output;
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

    #[test]
    fn execute_gba_launch_plan_and_format_output_formats_the_bitmap_capture_after_the_headless_bridge_and_viewer_spawn() {
        let launch_plan = build_test_launch_plan();
        let call_order = RefCell::new(Vec::new());

        let formatted_output = execute_gba_launch_plan_and_format_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &launch_plan,
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan, &launch_plan);
                call_order.borrow_mut().push("headless");
                Ok("Published frames: 1.\nbitmap-output path=C:/Projects/Dolrus/dolrus/captures/session.bmp".to_owned())
            },
            |received_launch_plan| {
                assert_eq!(received_launch_plan, &launch_plan);
                call_order.borrow_mut().push("viewer");
                Ok("C:/Projects/Dolrus/dolrus/target/debug/app-desktop.exe --view-gba-bitmap-file C:/Projects/Dolrus/dolrus/captures/session.bmp".to_owned())
            },
        )
        .unwrap();

        assert_eq!(*call_order.borrow(), vec!["headless", "viewer"]);
        assert!(formatted_output.contains("\nbitmap-output path=C:/Projects/Dolrus/dolrus/captures/session.bmp"));
        assert!(formatted_output.contains("\nnative-viewer status=spawned"));
    }

    #[test]
    fn execute_gba_launch_plan_and_format_output_reports_viewer_spawn_failures_without_hiding_the_capture_path() {
        let launch_plan = build_test_launch_plan();

        let formatted_output = execute_gba_launch_plan_and_format_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &launch_plan,
            |_working_directory, _received_launch_plan| Ok("Published frames: 1.".to_owned()),
            |_received_launch_plan| Err(DolrusError::new("viewer spawn failed")),
        )
        .unwrap();

        assert!(formatted_output.contains("\nbitmap-output path=captures/session.bmp"));
        assert!(formatted_output.contains("\nnative-viewer status=failed reason=viewer spawn failed"));
    }

    fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            bitmap_output_file_path: PathBuf::from("captures/session.bmp"),
        }
    }
}
