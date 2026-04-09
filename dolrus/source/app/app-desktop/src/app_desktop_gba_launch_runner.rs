use std::path::Path;

use common_errors::DolrusError;

use crate::{AppDesktopGbaLaunchPlan, format_gba_launch_execution};

pub fn execute_gba_launch_plan_and_format_output<HeadlessBridgeExecutor>(
    working_directory: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
    headless_bridge_executor: HeadlessBridgeExecutor,
) -> Result<String, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
{
    let headless_output = headless_bridge_executor(working_directory, launch_plan)?;

    Ok(format_gba_launch_execution(launch_plan, &headless_output))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use super::execute_gba_launch_plan_and_format_output;
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

    #[test]
    fn execute_gba_launch_plan_and_format_output_formats_the_bitmap_capture_after_the_headless_bridge() {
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
        )
        .unwrap();

        assert_eq!(*call_order.borrow(), vec!["headless"]);
        assert!(formatted_output.contains("\nbitmap-output path=C:/Projects/Dolrus/dolrus/captures/session.bmp"));
    }

    fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin"),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            bitmap_output_file_path: PathBuf::from("captures/session.bmp"),
        }
    }
}
