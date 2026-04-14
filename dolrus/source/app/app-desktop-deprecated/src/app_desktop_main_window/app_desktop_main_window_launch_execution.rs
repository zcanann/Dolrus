use std::path::Path;

use common_errors::DolrusError;

use crate::{
    AppDesktopGbaBitmapCapture, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind, execute_gba_launch_plan_through_headless_bridge,
    load_gba_bitmap_capture_from_file,
};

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
    require_bitmap_capture_launch_plan(&launch_plan)?;
    let headless_output = headless_bridge_executor(working_directory, &launch_plan)?;
    let bitmap_capture = bitmap_capture_loader(launch_plan.bitmap_output_file_path())?;

    Ok(AppDesktopMainWindowLaunchResult {
        launch_plan,
        headless_output,
        bitmap_capture,
    })
}

pub(crate) fn restore_gba_launch_result_with_bitmap_fallback(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
    persisted_headless_output: String,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError> {
    restore_gba_launch_result_with_bitmap_fallback_and_executor(
        working_directory,
        launch_plan,
        persisted_headless_output,
        execute_gba_launch_plan_through_headless_bridge,
        load_gba_bitmap_capture_from_file,
    )
}

pub(crate) fn restore_gba_launch_result_with_bitmap_fallback_and_executor<HeadlessBridgeExecutor, BitmapCaptureLoader>(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
    persisted_headless_output: String,
    headless_bridge_executor: HeadlessBridgeExecutor,
    mut bitmap_capture_loader: BitmapCaptureLoader,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapCaptureLoader: FnMut(&Path) -> Result<AppDesktopGbaBitmapCapture, DolrusError>,
{
    let launch_plan = upgrade_persisted_launch_plan_for_native_main_window(launch_plan);
    require_bitmap_capture_launch_plan(&launch_plan)?;

    match bitmap_capture_loader(launch_plan.bitmap_output_file_path()) {
        Ok(bitmap_capture) => Ok(AppDesktopMainWindowLaunchResult {
            launch_plan,
            headless_output: persisted_headless_output,
            bitmap_capture,
        }),
        Err(bitmap_load_error) => {
            log::warn!(
                "app-desktop could not restore the persisted GBA bitmap capture from '{}': {}. Replaying the last launch plan once.",
                launch_plan.bitmap_output_file_path().display(),
                bitmap_load_error
            );
            let replayed_headless_output = headless_bridge_executor(working_directory, &launch_plan).map_err(|replay_error| {
                DolrusError::new(format!(
                    "app-desktop could not restore the last successful GBA bitmap capture from '{}', and replaying the last launch plan also failed: bitmap load failed: {}; replay failed: {}",
                    launch_plan.bitmap_output_file_path().display(),
                    bitmap_load_error.message(),
                    replay_error.message(),
                ))
            })?;
            let bitmap_capture = bitmap_capture_loader(launch_plan.bitmap_output_file_path()).map_err(|replayed_bitmap_load_error| {
                DolrusError::new(format!(
                    "app-desktop replayed the last launch plan after failing to restore the persisted GBA bitmap capture from '{}', but could not load the regenerated bitmap: initial bitmap load failed: {}; regenerated bitmap load failed: {}",
                    launch_plan.bitmap_output_file_path().display(),
                    bitmap_load_error.message(),
                    replayed_bitmap_load_error.message(),
                ))
            })?;

            Ok(AppDesktopMainWindowLaunchResult {
                launch_plan,
                headless_output: replayed_headless_output,
                bitmap_capture,
            })
        }
    }
}

fn upgrade_persisted_launch_plan_for_native_main_window(launch_plan: AppDesktopGbaLaunchPlan) -> AppDesktopGbaLaunchPlan {
    if launch_plan.render_output_kind() != AppDesktopGbaRenderOutputKind::HtmlViewer {
        return launch_plan;
    }

    let upgraded_bitmap_output_file_path = launch_plan.render_output_file_path().with_extension("bmp");
    log::warn!(
        "app-desktop native main window upgraded a persisted HTML GBA launch plan from '{}' to '{}' so it can restore a bitmap capture.",
        launch_plan.render_output_file_path().display(),
        upgraded_bitmap_output_file_path.display(),
    );

    AppDesktopGbaLaunchPlan {
        render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
        render_output_file_path: upgraded_bitmap_output_file_path,
        ..launch_plan
    }
}

fn require_bitmap_capture_launch_plan(launch_plan: &AppDesktopGbaLaunchPlan) -> Result<(), DolrusError> {
    if launch_plan.render_output_kind() != AppDesktopGbaRenderOutputKind::BitmapCapture {
        return Err(DolrusError::new(format!(
            "app-desktop native main window only supports bitmap render output, but the launch plan uses kind={}",
            launch_plan.render_output_kind().label(),
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::{Path, PathBuf};

    use common_errors::DolrusError;

    use super::{execute_gba_launch_plan_and_load_bitmap_capture_with_executor, restore_gba_launch_result_with_bitmap_fallback_and_executor};
    use crate::{AppDesktopGbaBitmapCapture, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind};

    #[test]
    fn execute_gba_launch_plan_and_load_bitmap_capture_passes_the_launch_plan_through_headless_and_bitmap_loading() {
        let launch_plan = build_test_launch_plan();

        let launch_result = execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan.clone(),
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan, &launch_plan);
                Ok("Published frames: 1.".to_owned())
            },
            |bitmap_file_path| {
                assert_eq!(bitmap_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
                Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                    bitmap_file_path.to_path_buf(),
                    240,
                    160,
                    vec![0xAA; 240 * 160 * 4],
                ))
            },
        )
        .unwrap();

        assert_eq!(launch_result.launch_plan, launch_plan);
        assert_eq!(launch_result.headless_output, "Published frames: 1.");
        assert_eq!(launch_result.bitmap_capture.width(), 240);
        assert_eq!(launch_result.bitmap_capture.height(), 160);
    }

    #[test]
    fn execute_gba_launch_plan_and_load_bitmap_capture_rejects_html_viewer_launch_plans_before_running_the_headless_bridge() {
        let headless_bridge_call_count = Cell::new(0);
        let bitmap_load_call_count = Cell::new(0);

        let error = execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            build_test_html_launch_plan(),
            |_working_directory, _received_launch_plan| {
                headless_bridge_call_count.set(headless_bridge_call_count.get() + 1);
                Ok("Published frames: 1.".to_owned())
            },
            |_bitmap_file_path| {
                bitmap_load_call_count.set(bitmap_load_call_count.get() + 1);
                Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                    PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
                    240,
                    160,
                    vec![0xAA; 240 * 160 * 4],
                ))
            },
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop native main window only supports bitmap render output, but the launch plan uses kind=html"
        );
        assert_eq!(headless_bridge_call_count.get(), 0);
        assert_eq!(bitmap_load_call_count.get(), 0);
    }

    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_keeps_the_persisted_headless_output_when_the_bitmap_still_exists() {
        let launch_plan = build_test_launch_plan();
        let headless_bridge_call_count = Cell::new(0);
        let bitmap_load_call_count = Cell::new(0);

        let restored_launch_result = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan.clone(),
            "Published frames: 1.".to_owned(),
            |_working_directory, _received_launch_plan| {
                headless_bridge_call_count.set(headless_bridge_call_count.get() + 1);
                Ok("unexpected replay".to_owned())
            },
            |bitmap_file_path| {
                bitmap_load_call_count.set(bitmap_load_call_count.get() + 1);
                Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                    bitmap_file_path.to_path_buf(),
                    240,
                    160,
                    vec![0x11; 240 * 160 * 4],
                ))
            },
        )
        .unwrap();

        assert_eq!(restored_launch_result.launch_plan, launch_plan);
        assert_eq!(restored_launch_result.headless_output, "Published frames: 1.");
        assert_eq!(restored_launch_result.bitmap_capture.width(), 240);
        assert_eq!(headless_bridge_call_count.get(), 0);
        assert_eq!(bitmap_load_call_count.get(), 1);
    }

    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_replays_the_launch_plan_when_the_persisted_bitmap_is_missing() {
        let launch_plan = build_test_launch_plan();
        let bitmap_load_call_count = Cell::new(0);

        let restored_launch_result = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan.clone(),
            "Persisted frames: 1.".to_owned(),
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan, &launch_plan);
                Ok("Replayed frames: 2.".to_owned())
            },
            |bitmap_file_path| {
                bitmap_load_call_count.set(bitmap_load_call_count.get() + 1);
                if bitmap_load_call_count.get() == 1 {
                    return Err(DolrusError::new(format!("missing bitmap '{}'", bitmap_file_path.display())));
                }

                Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                    bitmap_file_path.to_path_buf(),
                    480,
                    320,
                    vec![0x33; 480 * 320 * 4],
                ))
            },
        )
        .unwrap();

        assert_eq!(restored_launch_result.launch_plan, launch_plan);
        assert_eq!(restored_launch_result.headless_output, "Replayed frames: 2.");
        assert_eq!(restored_launch_result.bitmap_capture.width(), 480);
        assert_eq!(restored_launch_result.bitmap_capture.height(), 320);
        assert_eq!(bitmap_load_call_count.get(), 2);
    }

    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_upgrades_html_viewer_launch_plans_to_bitmap_capture() {
        let headless_bridge_call_count = Cell::new(0);
        let bitmap_load_call_count = Cell::new(0);

        let restored_launch_result = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            build_test_html_launch_plan(),
            "Persisted frames: 1.".to_owned(),
            |_working_directory, _received_launch_plan| {
                headless_bridge_call_count.set(headless_bridge_call_count.get() + 1);
                Ok("unexpected replay".to_owned())
            },
            |bitmap_file_path| {
                bitmap_load_call_count.set(bitmap_load_call_count.get() + 1);
                assert_eq!(bitmap_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
                Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                    bitmap_file_path.to_path_buf(),
                    240,
                    160,
                    vec![0x22; 240 * 160 * 4],
                ))
            },
        )
        .unwrap();

        assert_eq!(
            restored_launch_result.launch_plan.render_output_kind(),
            AppDesktopGbaRenderOutputKind::BitmapCapture
        );
        assert_eq!(
            restored_launch_result.launch_plan.bitmap_output_file_path(),
            Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp")
        );
        assert_eq!(restored_launch_result.headless_output, "Persisted frames: 1.");
        assert_eq!(restored_launch_result.bitmap_capture.width(), 240);
        assert_eq!(headless_bridge_call_count.get(), 0);
        assert_eq!(bitmap_load_call_count.get(), 1);
    }

    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_reports_both_restore_and_replay_failures() {
        let launch_plan = build_test_launch_plan();

        let restore_error = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan,
            "Persisted frames: 1.".to_owned(),
            |_working_directory, _received_launch_plan| Err(DolrusError::new("headless replay failed")),
            |_bitmap_file_path| Err(DolrusError::new("missing bitmap")),
        )
        .unwrap_err();

        assert_eq!(
            restore_error.message(),
            "app-desktop could not restore the last successful GBA bitmap capture from 'C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp', and replaying the last launch plan also failed: bitmap load failed: missing bitmap; replay failed: headless replay failed"
        );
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
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
        }
    }

    fn build_test_html_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav")),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
        }
    }
}
