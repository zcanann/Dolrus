use std::path::Path;

use common_errors::DolrusError;

use crate::{AppDesktopGbaLaunchPlan, format_gba_launch_execution};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppDesktopGbaViewerOpenStatus {
    Opened {
        viewer_kind_label: &'static str,
        command_line: String,
    },
    OpenedWithFallback {
        viewer_kind_label: &'static str,
        fallback_from_viewer_kind_label: &'static str,
        fallback_failure_message: String,
        command_line: String,
    },
    Failed {
        viewer_kind_label: &'static str,
        failure_message: String,
    },
}

pub fn execute_gba_launch_plan_and_format_output<HeadlessBridgeExecutor, RenderOutputOpener>(
    working_directory: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
    headless_bridge_executor: HeadlessBridgeExecutor,
    render_output_opener: RenderOutputOpener,
) -> Result<String, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    RenderOutputOpener: FnOnce(&AppDesktopGbaLaunchPlan) -> AppDesktopGbaViewerOpenStatus,
{
    let headless_output = headless_bridge_executor(working_directory, launch_plan)?;
    let viewer_open_status = render_output_opener(launch_plan);

    Ok(format_gba_launch_execution(launch_plan, &headless_output, &viewer_open_status))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use super::{AppDesktopGbaViewerOpenStatus, execute_gba_launch_plan_and_format_output};
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind};

    #[test]
    fn execute_gba_launch_plan_and_format_output_formats_the_render_output_after_the_headless_bridge_and_output_open() {
        let launch_plan = build_test_launch_plan();
        let call_order = RefCell::new(Vec::new());

        let formatted_output = execute_gba_launch_plan_and_format_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &launch_plan,
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan, &launch_plan);
                call_order.borrow_mut().push("headless");
                Ok("Published frames: 1.\nrender-output kind=html path=C:/Projects/Dolrus/dolrus/captures/session.html".to_owned())
            },
            |received_launch_plan| {
                assert_eq!(received_launch_plan, &launch_plan);
                call_order.borrow_mut().push("viewer-open");
                AppDesktopGbaViewerOpenStatus::Opened {
                    viewer_kind_label: "html",
                    command_line: "browser path=C:/Projects/Dolrus/dolrus/captures/session.html".to_owned(),
                }
            },
        )
        .unwrap();

        assert_eq!(*call_order.borrow(), vec!["headless", "viewer-open"]);
        assert!(formatted_output.contains("\nRender output (html): captures/session.html"));
        assert!(formatted_output.contains("\nviewer-open kind=html status=opened"));
    }

    #[test]
    fn execute_gba_launch_plan_and_format_output_reports_output_open_failures_without_hiding_the_render_output_path() {
        let launch_plan = build_test_launch_plan();

        let formatted_output = execute_gba_launch_plan_and_format_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &launch_plan,
            |_working_directory, _received_launch_plan| Ok("Published frames: 1.".to_owned()),
            |_received_launch_plan| AppDesktopGbaViewerOpenStatus::Failed {
                viewer_kind_label: "html",
                failure_message: "viewer spawn failed".to_owned(),
            },
        )
        .unwrap();

        assert!(formatted_output.contains("\nRender output (html): captures/session.html"));
        assert!(formatted_output.contains("\nviewer-open kind=html status=failed reason=viewer spawn failed"));
    }

    fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav")),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            render_output_file_path: PathBuf::from("captures/session.html"),
            bitmap_output_file_path: None,
        }
    }
}
