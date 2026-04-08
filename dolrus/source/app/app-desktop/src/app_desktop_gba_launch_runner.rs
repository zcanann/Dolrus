use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use crate::{AppDesktopGbaLaunchPlan, format_gba_launch_execution};

pub fn execute_gba_launch_plan_and_format_output<HeadlessBridgeExecutor, HtmlViewerOpener>(
    working_directory: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
    headless_bridge_executor: HeadlessBridgeExecutor,
    html_viewer_opener: HtmlViewerOpener,
) -> Result<String, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    HtmlViewerOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let headless_output = headless_bridge_executor(working_directory, launch_plan)?;
    let opened_html_viewer_file_path = html_viewer_opener(working_directory, launch_plan.html_viewer_output_file_path())?;

    Ok(format_gba_launch_execution(launch_plan, &opened_html_viewer_file_path, &headless_output))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use super::execute_gba_launch_plan_and_format_output;
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

    #[test]
    fn execute_gba_launch_plan_and_format_output_runs_the_browser_open_after_the_headless_bridge() {
        let launch_plan = build_test_launch_plan();
        let call_order = RefCell::new(Vec::new());

        let formatted_output = execute_gba_launch_plan_and_format_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &launch_plan,
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan, &launch_plan);
                call_order.borrow_mut().push("headless");
                Ok("Published frames: 1.".to_owned())
            },
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(html_viewer_file_path, Path::new("captures/session.html"));
                call_order.borrow_mut().push("browser");
                Ok(PathBuf::from("C:/Projects/Dolrus/dolrus/captures/session.html"))
            },
        )
        .unwrap();

        assert_eq!(*call_order.borrow(), vec!["headless", "browser"]);
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nhtml-viewer-output path=C:/Projects/Dolrus/dolrus/captures/session.html"));
    }

    fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin"),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            html_viewer_output_file_path: PathBuf::from("captures/session.html"),
        }
    }
}
