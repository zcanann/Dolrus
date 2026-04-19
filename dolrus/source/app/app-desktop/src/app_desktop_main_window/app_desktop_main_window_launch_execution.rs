use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use platform_browser_launch::open_html_viewer_file_path_in_default_browser;

use crate::{AppDesktopGbaBitmapCapture, AppDesktopGbaLaunchPlan, execute_gba_launch_plan_through_headless_bridge, load_gba_bitmap_capture_from_file};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowLaunchResult {
    pub(crate) launch_plan: AppDesktopGbaLaunchPlan,
    pub(crate) headless_output: String,
    pub(crate) bitmap_capture: Option<AppDesktopGbaBitmapCapture>,
    pub(crate) bitmap_viewer_open_error_message: Option<String>,
    pub(crate) opened_html_viewer_file_path: Option<PathBuf>,
    pub(crate) html_viewer_open_error_message: Option<String>,
}

pub(crate) fn execute_gba_launch_plan_for_native_main_window(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError> {
    execute_gba_launch_plan_for_native_main_window_with_executor(
        working_directory,
        launch_plan,
        execute_gba_launch_plan_through_headless_bridge,
        load_gba_bitmap_capture_from_file,
        open_html_viewer_file_path_in_default_browser,
    )
}

pub(crate) fn execute_gba_launch_plan_for_native_main_window_with_executor<HeadlessBridgeExecutor, BitmapCaptureLoader, HtmlViewerFileOpener>(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
    headless_bridge_executor: HeadlessBridgeExecutor,
    bitmap_capture_loader: BitmapCaptureLoader,
    html_viewer_file_opener: HtmlViewerFileOpener,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapCaptureLoader: FnOnce(&Path) -> Result<AppDesktopGbaBitmapCapture, DolrusError>,
    HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let headless_output = headless_bridge_executor(working_directory, &launch_plan)?;
    let bitmap_capture = if let Some(bitmap_output_file_path) = launch_plan.bitmap_output_file_path() {
        Some(bitmap_capture_loader(bitmap_output_file_path)?)
    } else {
        None
    };
    let (opened_html_viewer_file_path, html_viewer_open_error_message) = if let Some(html_viewer_output_file_path) = launch_plan.html_viewer_output_file_path()
    {
        match html_viewer_file_opener(working_directory, html_viewer_output_file_path) {
            Ok(opened_html_viewer_file_path) => (Some(opened_html_viewer_file_path), None),
            Err(error) => (None, Some(error.message().to_owned())),
        }
    } else {
        (None, None)
    };

    Ok(AppDesktopMainWindowLaunchResult {
        headless_output: build_html_launch_output(
            headless_output,
            opened_html_viewer_file_path.as_deref(),
            html_viewer_open_error_message.as_deref(),
        ),
        bitmap_capture,
        bitmap_viewer_open_error_message: None,
        launch_plan,
        opened_html_viewer_file_path,
        html_viewer_open_error_message,
    })
}

#[cfg(feature = "gc-wii")]
pub(crate) fn restore_gba_launch_result_with_bitmap_fallback(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
    persisted_headless_output: String,
    persisted_opened_html_viewer_file_path: Option<PathBuf>,
    persisted_html_viewer_open_error_message: Option<String>,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError> {
    restore_gba_launch_result_with_bitmap_fallback_and_executor(
        working_directory,
        launch_plan,
        persisted_headless_output,
        persisted_opened_html_viewer_file_path,
        persisted_html_viewer_open_error_message,
        execute_gba_launch_plan_through_headless_bridge,
        load_gba_bitmap_capture_from_file,
        open_html_viewer_file_path_in_default_browser,
    )
}

pub(crate) fn restore_gba_launch_result_without_replay(
    launch_plan: AppDesktopGbaLaunchPlan,
    persisted_headless_output: String,
    persisted_opened_html_viewer_file_path: Option<PathBuf>,
    persisted_html_viewer_open_error_message: Option<String>,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError> {
    restore_gba_launch_result_without_replay_and_loader(
        launch_plan,
        persisted_headless_output,
        persisted_opened_html_viewer_file_path,
        persisted_html_viewer_open_error_message,
        load_gba_bitmap_capture_from_file,
    )
}

pub(crate) fn restore_gba_launch_result_without_replay_and_loader<BitmapCaptureLoader>(
    launch_plan: AppDesktopGbaLaunchPlan,
    persisted_headless_output: String,
    persisted_opened_html_viewer_file_path: Option<PathBuf>,
    persisted_html_viewer_open_error_message: Option<String>,
    mut bitmap_capture_loader: BitmapCaptureLoader,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError>
where
    BitmapCaptureLoader: FnMut(&Path) -> Result<AppDesktopGbaBitmapCapture, DolrusError>,
{
    if !launch_plan.publishes_bitmap_capture() {
        return Ok(AppDesktopMainWindowLaunchResult {
            launch_plan,
            headless_output: persisted_headless_output,
            bitmap_capture: None,
            bitmap_viewer_open_error_message: None,
            opened_html_viewer_file_path: persisted_opened_html_viewer_file_path,
            html_viewer_open_error_message: persisted_html_viewer_open_error_message,
        });
    }

    let bitmap_capture = launch_plan
        .bitmap_output_file_path()
        .and_then(|bitmap_output_file_path| match bitmap_capture_loader(bitmap_output_file_path) {
            Ok(bitmap_capture) => Some(bitmap_capture),
            Err(bitmap_load_error) => {
                log::warn!(
                    "app-desktop could not restore the persisted GBA bitmap capture from '{}': {}. Startup will keep the shell idle instead of replaying the launch.",
                    bitmap_output_file_path.display(),
                    bitmap_load_error
                );
                None
            }
        });

    Ok(AppDesktopMainWindowLaunchResult {
        launch_plan,
        headless_output: persisted_headless_output,
        bitmap_capture,
        bitmap_viewer_open_error_message: None,
        opened_html_viewer_file_path: persisted_opened_html_viewer_file_path,
        html_viewer_open_error_message: persisted_html_viewer_open_error_message,
    })
}

#[cfg(feature = "gc-wii")]
pub(crate) fn restore_gba_launch_result_with_bitmap_fallback_and_executor<HeadlessBridgeExecutor, BitmapCaptureLoader, HtmlViewerFileOpener>(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
    persisted_headless_output: String,
    persisted_opened_html_viewer_file_path: Option<PathBuf>,
    persisted_html_viewer_open_error_message: Option<String>,
    headless_bridge_executor: HeadlessBridgeExecutor,
    mut bitmap_capture_loader: BitmapCaptureLoader,
    html_viewer_file_opener: HtmlViewerFileOpener,
) -> Result<AppDesktopMainWindowLaunchResult, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapCaptureLoader: FnMut(&Path) -> Result<AppDesktopGbaBitmapCapture, DolrusError>,
    HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    if !launch_plan.publishes_bitmap_capture() {
        return Ok(AppDesktopMainWindowLaunchResult {
            launch_plan,
            headless_output: persisted_headless_output,
            bitmap_capture: None,
            bitmap_viewer_open_error_message: None,
            opened_html_viewer_file_path: persisted_opened_html_viewer_file_path,
            html_viewer_open_error_message: persisted_html_viewer_open_error_message,
        });
    }

    let bitmap_output_file_path = launch_plan
        .bitmap_output_file_path()
        .ok_or_else(|| DolrusError::new("app-desktop could not restore the last successful GBA bitmap capture because no bitmap output path was recorded."))?;

    match bitmap_capture_loader(bitmap_output_file_path) {
        Ok(bitmap_capture) => Ok(AppDesktopMainWindowLaunchResult {
            launch_plan,
            headless_output: persisted_headless_output,
            bitmap_capture: Some(bitmap_capture),
            bitmap_viewer_open_error_message: None,
            opened_html_viewer_file_path: persisted_opened_html_viewer_file_path,
            html_viewer_open_error_message: persisted_html_viewer_open_error_message,
        }),
        Err(bitmap_load_error) => {
            log::warn!(
                "app-desktop could not restore the persisted GBA bitmap capture from '{}': {}. Replaying the last launch plan once.",
                bitmap_output_file_path.display(),
                bitmap_load_error
            );
            let replayed_launch_result = if launch_plan.publishes_html_viewer() {
                let mut replayed_launch_result = execute_gba_launch_plan_for_native_main_window_with_executor(
                    working_directory,
                    launch_plan.clone(),
                    headless_bridge_executor,
                    |replayed_bitmap_file_path| bitmap_capture_loader(replayed_bitmap_file_path),
                    |_replay_working_directory, replayed_html_viewer_file_path| Ok(replayed_html_viewer_file_path.to_path_buf()),
                )
                .map_err(|replay_error| {
                    DolrusError::new(format!(
                        "app-desktop could not restore the last successful GBA bitmap capture from '{}', and replaying the last launch plan also failed: bitmap load failed: {}; replay failed: {}",
                        bitmap_output_file_path.display(),
                        bitmap_load_error.message(),
                        replay_error.message(),
                    ))
                })?;
                replayed_launch_result.opened_html_viewer_file_path = None;
                replayed_launch_result.html_viewer_open_error_message = None;
                replayed_launch_result
            } else {
                execute_gba_launch_plan_for_native_main_window_with_executor(
                    working_directory,
                    launch_plan.clone(),
                    headless_bridge_executor,
                    |replayed_bitmap_file_path| bitmap_capture_loader(replayed_bitmap_file_path),
                    html_viewer_file_opener,
                )
                .map_err(|replay_error| {
                    DolrusError::new(format!(
                        "app-desktop could not restore the last successful GBA bitmap capture from '{}', and replaying the last launch plan also failed: bitmap load failed: {}; replay failed: {}",
                        bitmap_output_file_path.display(),
                        bitmap_load_error.message(),
                        replay_error.message(),
                    ))
                })?
            };

            Ok(replayed_launch_result)
        }
    }
}

fn build_html_launch_output(
    headless_output: String,
    opened_html_viewer_file_path: Option<&Path>,
    html_viewer_open_error_message: Option<&str>,
) -> String {
    let mut output_lines = Vec::new();
    if !headless_output.is_empty() {
        output_lines.push(headless_output);
    }
    if let Some(opened_html_viewer_file_path) = opened_html_viewer_file_path {
        output_lines.push(format!("browser-open path={}", opened_html_viewer_file_path.display()));
    }
    if let Some(html_viewer_open_error_message) = html_viewer_open_error_message {
        output_lines.push(format!("browser-open failed reason={html_viewer_open_error_message}"));
    }

    output_lines.join("\n")
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::{Path, PathBuf};

    use common_errors::DolrusError;

    #[cfg(feature = "gc-wii")]
    use super::restore_gba_launch_result_with_bitmap_fallback_and_executor;
    use super::{execute_gba_launch_plan_for_native_main_window_with_executor, restore_gba_launch_result_without_replay_and_loader};
    use crate::{AppDesktopGbaBitmapCapture, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind};

    #[test]
    fn execute_gba_launch_plan_for_native_main_window_passes_bitmap_launches_through_headless_and_bitmap_loading() {
        let launch_plan = build_test_launch_plan();

        let launch_result = execute_gba_launch_plan_for_native_main_window_with_executor(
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
            |_working_directory, _html_viewer_file_path| {
                panic!("bitmap launches should not attempt to open an HTML viewer");
            },
        )
        .unwrap();

        assert_eq!(launch_result.launch_plan, launch_plan);
        assert_eq!(launch_result.headless_output, "Published frames: 1.");
        assert_eq!(launch_result.bitmap_capture.as_ref().unwrap().width(), 240);
        assert_eq!(launch_result.bitmap_capture.as_ref().unwrap().height(), 160);
        assert_eq!(launch_result.bitmap_viewer_open_error_message, None);
        assert_eq!(launch_result.opened_html_viewer_file_path, None);
        assert_eq!(launch_result.html_viewer_open_error_message, None);
    }

    #[test]
    fn execute_gba_launch_plan_for_native_main_window_opens_the_browser_for_html_launches() {
        let bitmap_load_call_count = Cell::new(0);

        let launch_result = execute_gba_launch_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            build_test_html_launch_plan(),
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::HtmlViewer);
                Ok("Published frames: 1.".to_owned())
            },
            |_bitmap_file_path| {
                bitmap_load_call_count.set(bitmap_load_call_count.get() + 1);
                unreachable!("html launches should not try to load bitmap captures")
            },
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(html_viewer_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
                Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"))
            },
        )
        .unwrap();

        assert_eq!(bitmap_load_call_count.get(), 0);
        assert_eq!(launch_result.bitmap_capture, None);
        assert_eq!(launch_result.bitmap_viewer_open_error_message, None);
        assert_eq!(
            launch_result.opened_html_viewer_file_path,
            Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"))
        );
        assert_eq!(launch_result.html_viewer_open_error_message, None);
        assert!(launch_result.headless_output.contains("Published frames: 1."));
        assert!(
            launch_result
                .headless_output
                .contains("browser-open path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html")
        );
    }

    #[test]
    fn execute_gba_launch_plan_for_native_main_window_keeps_bitmap_and_html_outputs_together() {
        let launch_plan = build_test_html_and_bitmap_launch_plan();

        let launch_result = execute_gba_launch_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan.clone(),
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan, &launch_plan);
                Ok("Published frames: 3.".to_owned())
            },
            |bitmap_file_path| {
                assert_eq!(bitmap_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
                Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                    bitmap_file_path.to_path_buf(),
                    240,
                    160,
                    vec![0xCC; 240 * 160 * 4],
                ))
            },
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(html_viewer_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
                Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"))
            },
        )
        .unwrap();

        assert_eq!(launch_result.launch_plan, launch_plan);
        assert_eq!(launch_result.bitmap_capture.as_ref().unwrap().width(), 240);
        assert_eq!(launch_result.bitmap_capture.as_ref().unwrap().height(), 160);
        assert_eq!(
            launch_result.opened_html_viewer_file_path,
            Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"))
        );
        assert_eq!(launch_result.html_viewer_open_error_message, None);
        assert!(launch_result.headless_output.contains("Published frames: 3."));
        assert!(
            launch_result
                .headless_output
                .contains("browser-open path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html")
        );
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_keeps_the_persisted_headless_output_when_the_bitmap_still_exists() {
        let launch_plan = build_test_launch_plan();
        let headless_bridge_call_count = Cell::new(0);
        let bitmap_load_call_count = Cell::new(0);

        let restored_launch_result = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan.clone(),
            "Published frames: 1.".to_owned(),
            None,
            None,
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
            |_working_directory, _html_viewer_file_path| {
                panic!("bitmap restore should not attempt to open an HTML viewer");
            },
        )
        .unwrap();

        assert_eq!(restored_launch_result.launch_plan, launch_plan);
        assert_eq!(restored_launch_result.headless_output, "Published frames: 1.");
        assert_eq!(restored_launch_result.bitmap_capture.as_ref().unwrap().width(), 240);
        assert_eq!(restored_launch_result.bitmap_viewer_open_error_message, None);
        assert_eq!(headless_bridge_call_count.get(), 0);
        assert_eq!(bitmap_load_call_count.get(), 1);
        assert_eq!(restored_launch_result.opened_html_viewer_file_path, None);
        assert_eq!(restored_launch_result.html_viewer_open_error_message, None);
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_replays_the_launch_plan_when_the_persisted_bitmap_is_missing() {
        let launch_plan = build_test_launch_plan();
        let bitmap_load_call_count = Cell::new(0);

        let restored_launch_result = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan.clone(),
            "Persisted frames: 1.".to_owned(),
            None,
            None,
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
            |_working_directory, _html_viewer_file_path| {
                panic!("bitmap replay should not attempt to open an HTML viewer");
            },
        )
        .unwrap();

        assert_eq!(restored_launch_result.launch_plan, launch_plan);
        assert_eq!(restored_launch_result.headless_output, "Replayed frames: 2.");
        assert_eq!(restored_launch_result.bitmap_capture.as_ref().unwrap().width(), 480);
        assert_eq!(restored_launch_result.bitmap_capture.as_ref().unwrap().height(), 320);
        assert_eq!(restored_launch_result.bitmap_viewer_open_error_message, None);
        assert_eq!(bitmap_load_call_count.get(), 2);
    }

    #[test]
    fn restore_gba_launch_result_without_replay_keeps_the_startup_restore_idle_when_the_bitmap_is_missing() {
        let launch_plan = build_test_launch_plan();
        let bitmap_load_call_count = Cell::new(0);

        let restored_launch_result =
            restore_gba_launch_result_without_replay_and_loader(launch_plan.clone(), "Persisted frames: 1.".to_owned(), None, None, |bitmap_file_path| {
                bitmap_load_call_count.set(bitmap_load_call_count.get() + 1);
                Err(DolrusError::new(format!("missing bitmap '{}'", bitmap_file_path.display())))
            })
            .unwrap();

        assert_eq!(restored_launch_result.launch_plan, launch_plan);
        assert_eq!(restored_launch_result.headless_output, "Persisted frames: 1.");
        assert_eq!(restored_launch_result.bitmap_capture, None);
        assert_eq!(restored_launch_result.bitmap_viewer_open_error_message, None);
        assert_eq!(restored_launch_result.opened_html_viewer_file_path, None);
        assert_eq!(restored_launch_result.html_viewer_open_error_message, None);
        assert_eq!(bitmap_load_call_count.get(), 1);
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_keeps_persisted_html_launches_as_html() {
        let restored_launch_result = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            build_test_html_launch_plan(),
            "Persisted frames: 1.".to_owned(),
            Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
            None,
            |_working_directory, _received_launch_plan| {
                panic!("restoring persisted html launches should not replay the headless bridge");
            },
            |_bitmap_file_path| {
                panic!("restoring persisted html launches should not load bitmap captures");
            },
            |_working_directory, _html_viewer_file_path| {
                panic!("restoring persisted html launches should not reopen the browser");
            },
        )
        .unwrap();

        assert_eq!(
            restored_launch_result.launch_plan.render_output_kind(),
            AppDesktopGbaRenderOutputKind::HtmlViewer
        );
        assert_eq!(restored_launch_result.headless_output, "Persisted frames: 1.");
        assert_eq!(restored_launch_result.bitmap_capture, None);
        assert_eq!(restored_launch_result.bitmap_viewer_open_error_message, None);
        assert_eq!(
            restored_launch_result.opened_html_viewer_file_path,
            Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"))
        );
        assert_eq!(restored_launch_result.html_viewer_open_error_message, None);
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn restore_gba_launch_result_with_bitmap_fallback_reports_both_restore_and_replay_failures() {
        let launch_plan = build_test_launch_plan();

        let restore_error = restore_gba_launch_result_with_bitmap_fallback_and_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan,
            "Persisted frames: 1.".to_owned(),
            None,
            None,
            |_working_directory, _received_launch_plan| Err(DolrusError::new("headless replay failed")),
            |_bitmap_file_path| Err(DolrusError::new("missing bitmap")),
            |_working_directory, _html_viewer_file_path| {
                panic!("bitmap restore failure test should not attempt to open an HTML viewer");
            },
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
            bitmap_output_file_path: None,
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
            bitmap_output_file_path: None,
        }
    }

    fn build_test_html_and_bitmap_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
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
        }
    }
}
