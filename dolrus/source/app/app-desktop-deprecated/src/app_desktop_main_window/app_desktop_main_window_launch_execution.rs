use std::path::Path;

use common_errors::DolrusError;

use crate::{AppDesktopGbaBitmapCapture, AppDesktopGbaLaunchPlan, execute_gba_launch_plan_through_headless_bridge, load_gba_bitmap_capture_from_file};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowLaunchResult {
    pub(crate) launch_plan: AppDesktopGbaLaunchPlan,
    pub(crate) headless_output: String,
    pub(crate) bitmap_capture: AppDesktopGbaBitmapCapture,
}

pub(crate) fn execute_gba_launch_plan_and_load_bitmap_capture(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError> {
    execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
        working_directory,
        launch_plan,
        execute_gba_launch_plan_through_headless_bridge,
        load_gba_bitmap_capture_from_file,
    )
}

pub(crate) fn execute_gba_launch_plan_and_load_bitmap_capture_with_executor<HeadlessBridgeExecutor, BitmapCaptureLoader>(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
    headless_bridge_executor: HeadlessBridgeExecutor,
    bitmap_capture_loader: BitmapCaptureLoader,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapCaptureLoader: FnOnce(&Path) -> Result<AppDesktopGbaBitmapCapture, DolrusError>,
{
    let headless_output = headless_bridge_executor(working_directory, &launch_plan)?;
    let bitmap_capture = bitmap_capture_loader(launch_plan.bitmap_output_file_path())?;

    Ok(AppDesktopMainWindowLaunchResult {
        launch_plan,
        headless_output,
        bitmap_capture,
    })
}
