use std::io::{self, Write};
use std::path::{Path, PathBuf};

use app_desktop::{
    AppDesktopCommand, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaOpenTarget, AppDesktopGbaRenderOutputKind,
    AppDesktopGbaViewerOpenStatus, build_gba_open_bitmap_launch_plan, build_gba_open_html_and_bitmap_launch_plan, build_gba_open_launch_plan,
    execute_gba_launch_plan_and_format_output, execute_gba_launch_plan_through_headless_bridge, format_app_desktop_help_text, format_gba_failure_report,
    load_gba_game_library_browse_catalog, resolve_direct_gba_rom_file_path, show_app_desktop_main_window_in_native_window,
    show_gba_bitmap_capture_in_native_viewer, spawn_gba_bitmap_viewer_process,
};
#[cfg(feature = "gc-wii")]
use app_desktop::{
    AppDesktopGcWiiDiscDiagnosticsOptions, AppDesktopGcWiiDiscDiagnosticsPlan, build_gc_wii_disc_diagnostics_plan,
    execute_gc_wii_disc_diagnostics_through_headless_bridge, format_gc_wii_disc_diagnostics_execution, load_gc_wii_disc_diagnostics_manifest_for_plan,
    load_gc_wii_disc_diagnostics_summary,
};
use app_gba_game_library::resolve_game_library_gba_rom_query;
use common_errors::DolrusError;
use platform_browser_launch::open_html_viewer_file_path_in_default_browser;

fn main() {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let mut standard_output = io::stdout();

    match run_app_desktop(&arguments, &mut standard_output) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("Dolrus desktop run failed: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(feature = "gc-wii")]
fn run_app_desktop<OutputWriter>(
    arguments: &[String],
    output_writer: &mut OutputWriter,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
{
    let working_directory =
        std::env::current_dir().map_err(|error| DolrusError::new(format!("app-desktop could not determine the current working directory: {error}")))?;
    let current_executable_path =
        std::env::current_exe().map_err(|error| DolrusError::new(format!("app-desktop could not determine its current executable path: {error}")))?;

    run_app_desktop_with_arguments_and_working_directory_and_io(
        arguments,
        &working_directory,
        &current_executable_path,
        output_writer,
        execute_gba_launch_plan_through_headless_bridge,
        execute_gc_wii_disc_diagnostics_through_headless_bridge,
        open_html_viewer_file_path_in_default_browser,
        spawn_gba_bitmap_viewer_process,
        show_gba_bitmap_capture_in_native_viewer,
        show_app_desktop_main_window_in_native_window,
    )
}

#[cfg(not(feature = "gc-wii"))]
fn run_app_desktop<OutputWriter>(
    arguments: &[String],
    output_writer: &mut OutputWriter,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
{
    let working_directory =
        std::env::current_dir().map_err(|error| DolrusError::new(format!("app-desktop could not determine the current working directory: {error}")))?;
    let current_executable_path =
        std::env::current_exe().map_err(|error| DolrusError::new(format!("app-desktop could not determine its current executable path: {error}")))?;

    run_app_desktop_with_arguments_and_working_directory_and_io(
        arguments,
        &working_directory,
        &current_executable_path,
        output_writer,
        execute_gba_launch_plan_through_headless_bridge,
        open_html_viewer_file_path_in_default_browser,
        spawn_gba_bitmap_viewer_process,
        show_gba_bitmap_capture_in_native_viewer,
        show_app_desktop_main_window_in_native_window,
    )
}

#[cfg(feature = "gc-wii")]
fn run_app_desktop_with_arguments_and_working_directory_and_io<
    OutputWriter,
    HeadlessBridgeExecutor,
    GcWiiDiagnosticsExecutor,
    HtmlViewerFileOpener,
    BitmapViewerProcessSpawner,
    BitmapViewerWindowOpener,
    MainWindowOpener,
>(
    arguments: &[String],
    working_directory: &Path,
    current_executable_path: &Path,
    output_writer: &mut OutputWriter,
    headless_bridge_executor: HeadlessBridgeExecutor,
    gc_wii_diagnostics_executor: GcWiiDiagnosticsExecutor,
    html_viewer_file_opener: HtmlViewerFileOpener,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
    bitmap_viewer_window_opener: BitmapViewerWindowOpener,
    main_window_opener: MainWindowOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    GcWiiDiagnosticsExecutor: FnOnce(&Path, &AppDesktopGcWiiDiscDiagnosticsPlan) -> Result<String, DolrusError>,
    HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerWindowOpener: FnOnce(&Path) -> Result<(), DolrusError>,
    MainWindowOpener: FnOnce(&Path) -> Result<(), DolrusError>,
{
    let parsed_command = AppDesktopCommand::parse(arguments, working_directory)
        .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "argument parsing", error, None, &[], None))?;

    match parsed_command {
        AppDesktopCommand::HelpRequested => write_output(output_writer, &format_app_desktop_help_text()),
        AppDesktopCommand::ViewGbaBitmapCapture { bitmap_file_path } => bitmap_viewer_window_opener(&bitmap_file_path)
            .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "native bitmap viewer", error, None, &[], None)),
        AppDesktopCommand::RunGcWiiDiscDiagnostics { diagnostics_options } => {
            execute_gc_wii_disc_diagnostics_and_write_output(working_directory, output_writer, &diagnostics_options, gc_wii_diagnostics_executor)
        }
        AppDesktopCommand::OpenMainWindow => main_window_opener(working_directory)
            .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "native main window", error, None, &[], None)),
        AppDesktopCommand::OpenGbaRoms {
            open_targets,
            use_repo_gba_bios,
            html_viewer_output_file_path,
            bitmap_output_file_path,
        } => {
            let selected_rom_file_paths = open_targets
                .iter()
                .enumerate()
                .map(|(console_index, open_target)| resolve_gba_open_target_to_rom_file_path(working_directory, console_index, open_target))
                .collect::<Result<Vec<_>, DolrusError>>()
                .map_err(|error| {
                    report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "launch target resolution", error, None, &[], None)
                })?;

            execute_selected_rom_file_paths_and_write_output(
                arguments,
                working_directory,
                current_executable_path,
                output_writer,
                &selected_rom_file_paths,
                use_repo_gba_bios,
                html_viewer_output_file_path.as_deref(),
                bitmap_output_file_path.as_deref(),
                None,
                headless_bridge_executor,
                html_viewer_file_opener,
                bitmap_viewer_process_spawner,
            )
        }
    }
}

#[cfg(not(feature = "gc-wii"))]
fn run_app_desktop_with_arguments_and_working_directory_and_io<
    OutputWriter,
    HeadlessBridgeExecutor,
    HtmlViewerFileOpener,
    BitmapViewerProcessSpawner,
    BitmapViewerWindowOpener,
    MainWindowOpener,
>(
    arguments: &[String],
    working_directory: &Path,
    current_executable_path: &Path,
    output_writer: &mut OutputWriter,
    headless_bridge_executor: HeadlessBridgeExecutor,
    html_viewer_file_opener: HtmlViewerFileOpener,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
    bitmap_viewer_window_opener: BitmapViewerWindowOpener,
    main_window_opener: MainWindowOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerWindowOpener: FnOnce(&Path) -> Result<(), DolrusError>,
    MainWindowOpener: FnOnce(&Path) -> Result<(), DolrusError>,
{
    let parsed_command = AppDesktopCommand::parse(arguments, working_directory)
        .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "argument parsing", error, None, &[], None))?;

    match parsed_command {
        AppDesktopCommand::HelpRequested => write_output(output_writer, &format_app_desktop_help_text()),
        AppDesktopCommand::ViewGbaBitmapCapture { bitmap_file_path } => bitmap_viewer_window_opener(&bitmap_file_path)
            .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "native bitmap viewer", error, None, &[], None)),
        AppDesktopCommand::OpenMainWindow => main_window_opener(working_directory)
            .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "native main window", error, None, &[], None)),
        AppDesktopCommand::OpenGbaRoms {
            open_targets,
            use_repo_gba_bios,
            html_viewer_output_file_path,
            bitmap_output_file_path,
        } => {
            let selected_rom_file_paths = open_targets
                .iter()
                .enumerate()
                .map(|(console_index, open_target)| resolve_gba_open_target_to_rom_file_path(working_directory, console_index, open_target))
                .collect::<Result<Vec<_>, DolrusError>>()
                .map_err(|error| {
                    report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "launch target resolution", error, None, &[], None)
                })?;

            execute_selected_rom_file_paths_and_write_output(
                arguments,
                working_directory,
                current_executable_path,
                output_writer,
                &selected_rom_file_paths,
                use_repo_gba_bios,
                html_viewer_output_file_path.as_deref(),
                bitmap_output_file_path.as_deref(),
                None,
                headless_bridge_executor,
                html_viewer_file_opener,
                bitmap_viewer_process_spawner,
            )
        }
    }
}

#[cfg(feature = "gc-wii")]
fn execute_gc_wii_disc_diagnostics_and_write_output<OutputWriter, GcWiiDiagnosticsExecutor>(
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    diagnostics_options: &AppDesktopGcWiiDiscDiagnosticsOptions,
    gc_wii_diagnostics_executor: GcWiiDiagnosticsExecutor,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    GcWiiDiagnosticsExecutor: FnOnce(&Path, &AppDesktopGcWiiDiscDiagnosticsPlan) -> Result<String, DolrusError>,
{
    let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(working_directory, diagnostics_options)?;
    let headless_output = gc_wii_diagnostics_executor(working_directory, &diagnostics_plan)?;
    let diagnostics_manifest = load_gc_wii_disc_diagnostics_manifest_for_plan(working_directory, &diagnostics_plan)?;
    let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(working_directory, &diagnostics_manifest)?;
    let formatted_output = format_gc_wii_disc_diagnostics_execution(
        working_directory,
        &diagnostics_plan,
        &diagnostics_manifest,
        &diagnostics_summary,
        &headless_output,
    );

    write_output(output_writer, &formatted_output)
}

fn execute_selected_rom_file_paths_and_write_output<OutputWriter, HeadlessBridgeExecutor, HtmlViewerFileOpener, BitmapViewerProcessSpawner>(
    arguments: &[String],
    working_directory: &Path,
    current_executable_path: &Path,
    output_writer: &mut OutputWriter,
    selected_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    html_viewer_output_file_path: Option<&Path>,
    bitmap_output_file_path: Option<&Path>,
    browse_catalog: Option<&app_desktop::AppDesktopGbaBrowseCatalog>,
    headless_bridge_executor: HeadlessBridgeExecutor,
    html_viewer_file_opener: HtmlViewerFileOpener,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
{
    let launch_plan = build_launch_plan_for_selected_rom_file_paths(
        working_directory,
        selected_rom_file_paths,
        use_repo_gba_bios,
        html_viewer_output_file_path,
        bitmap_output_file_path,
    )
    .map_err(|error| {
        report_gba_failure_and_wrap_error(
            arguments,
            working_directory,
            output_writer,
            "launch plan build",
            error,
            browse_catalog,
            selected_rom_file_paths,
            None,
        )
    })?;

    let formatted_launch_output = execute_gba_launch_plan_and_format_output(working_directory, &launch_plan, headless_bridge_executor, |launch_plan| {
        open_launch_plan_render_output(
            working_directory,
            current_executable_path,
            launch_plan,
            html_viewer_file_opener,
            bitmap_viewer_process_spawner,
        )
    })
    .map_err(|error| {
        report_gba_failure_and_wrap_error(
            arguments,
            working_directory,
            output_writer,
            "launch execution",
            error,
            browse_catalog,
            selected_rom_file_paths,
            Some(&launch_plan),
        )
    })?;

    write_output(output_writer, &formatted_launch_output)
}

fn build_launch_plan_for_selected_rom_file_paths(
    working_directory: &Path,
    selected_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    html_viewer_output_file_path: Option<&Path>,
    bitmap_output_file_path: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    if let (Some(html_viewer_output_file_path), Some(bitmap_output_file_path)) = (html_viewer_output_file_path, bitmap_output_file_path) {
        return build_gba_open_html_and_bitmap_launch_plan(
            working_directory,
            selected_rom_file_paths,
            use_repo_gba_bios,
            Some(html_viewer_output_file_path),
            Some(bitmap_output_file_path),
        );
    }

    if let Some(bitmap_output_file_path) = bitmap_output_file_path {
        return build_gba_open_bitmap_launch_plan(working_directory, selected_rom_file_paths, use_repo_gba_bios, Some(bitmap_output_file_path));
    }

    if let Some(html_viewer_output_file_path) = html_viewer_output_file_path {
        return build_gba_open_launch_plan(
            working_directory,
            selected_rom_file_paths,
            use_repo_gba_bios,
            Some(html_viewer_output_file_path),
        );
    }

    build_gba_open_html_and_bitmap_launch_plan(working_directory, selected_rom_file_paths, use_repo_gba_bios, None, None)
}

fn open_launch_plan_render_output<HtmlViewerFileOpener, BitmapViewerProcessSpawner>(
    working_directory: &Path,
    current_executable_path: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
    html_viewer_file_opener: HtmlViewerFileOpener,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
) -> AppDesktopGbaViewerOpenStatus
where
    HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
{
    if let Some(html_viewer_output_file_path) = launch_plan.html_viewer_output_file_path() {
        return match html_viewer_file_opener(working_directory, html_viewer_output_file_path) {
            Ok(opened_file_path) => AppDesktopGbaViewerOpenStatus::Opened {
                viewer_kind_label: "html",
                command_line: format!("browser-open path={}", opened_file_path.display()),
            },
            Err(html_open_error) => {
                if launch_plan.bitmap_output_file_path().is_some() {
                    return match bitmap_viewer_process_spawner(current_executable_path, launch_plan) {
                        Ok(command_line) => AppDesktopGbaViewerOpenStatus::OpenedWithFallback {
                            viewer_kind_label: "bitmap",
                            fallback_from_viewer_kind_label: "html",
                            fallback_failure_message: html_open_error.message().to_owned(),
                            command_line,
                        },
                        Err(bitmap_open_error) => AppDesktopGbaViewerOpenStatus::Failed {
                            viewer_kind_label: "html + bitmap",
                            failure_message: format!(
                                "browser open failed: {}; bitmap viewer fallback failed: {}",
                                html_open_error.message(),
                                bitmap_open_error.message()
                            ),
                        },
                    };
                }

                AppDesktopGbaViewerOpenStatus::Failed {
                    viewer_kind_label: "html",
                    failure_message: html_open_error.message().to_owned(),
                }
            }
        };
    }

    debug_assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::BitmapCapture);
    match bitmap_viewer_process_spawner(current_executable_path, launch_plan) {
        Ok(command_line) => AppDesktopGbaViewerOpenStatus::Opened {
            viewer_kind_label: "bitmap",
            command_line,
        },
        Err(bitmap_open_error) => AppDesktopGbaViewerOpenStatus::Failed {
            viewer_kind_label: "bitmap",
            failure_message: bitmap_open_error.message().to_owned(),
        },
    }
}

fn resolve_gba_open_target_to_rom_file_path(
    working_directory: &Path,
    console_index: usize,
    open_target: &AppDesktopGbaOpenTarget,
) -> Result<PathBuf, DolrusError> {
    match open_target {
        AppDesktopGbaOpenTarget::GameLibraryQuery(rom_query) => Ok(PathBuf::from(resolve_game_library_gba_rom_query(
            working_directory,
            console_index,
            rom_query,
            "--open-game-library-gba-rom",
        )?)),
        AppDesktopGbaOpenTarget::RomFilePath(rom_file_path) => resolve_direct_gba_rom_file_path(working_directory, rom_file_path, ""),
    }
}

fn write_output<OutputWriter>(
    output_writer: &mut OutputWriter,
    output: &str,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
{
    match output_writer
        .write_all(output.as_bytes())
        .and_then(|()| output_writer.flush())
    {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(DolrusError::new(format!("app-desktop could not write output: {error}"))),
    }
}

fn report_gba_failure_and_wrap_error<OutputWriter>(
    arguments: &[String],
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    failure_phase: &str,
    original_error: DolrusError,
    browse_catalog: Option<&app_desktop::AppDesktopGbaBrowseCatalog>,
    attempted_rom_file_paths: &[PathBuf],
    attempted_launch_plan: Option<&AppDesktopGbaLaunchPlan>,
) -> DolrusError
where
    OutputWriter: Write,
{
    let original_message = original_error.message().to_owned();
    let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
        arguments,
        failure_phase,
        original_message.clone(),
        attempted_rom_file_paths.to_vec(),
        attempted_launch_plan.cloned(),
        browse_catalog
            .cloned()
            .or_else(|| load_gba_game_library_browse_catalog(working_directory).ok()),
    );

    let summary_output = format!("\n{}", format_gba_failure_report(&failure_surface_spec));
    if let Err(output_error) = write_output(output_writer, &summary_output) {
        return DolrusError::new(format!(
            "{original_message}; additionally app-desktop could not report the failure through stdout: {}",
            output_error.message(),
        ));
    }

    DolrusError::new(original_message)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{self, Write};
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{build_launch_plan_for_selected_rom_file_paths, open_launch_plan_render_output, write_output};
    use app_desktop::{AppDesktopGbaRenderOutputKind, AppDesktopGbaViewerOpenStatus};
    use common_errors::DolrusError;

    struct FlushTrackingWriter {
        written_bytes: Vec<u8>,
        flushed: bool,
    }

    impl FlushTrackingWriter {
        fn new() -> Self {
            Self {
                written_bytes: Vec::new(),
                flushed: false,
            }
        }
    }

    impl Write for FlushTrackingWriter {
        fn write(
            &mut self,
            buffer: &[u8],
        ) -> io::Result<usize> {
            self.written_bytes.extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.flushed = true;
            Ok(())
        }
    }

    struct BrokenPipeWriter;

    impl Write for BrokenPipeWriter {
        fn write(
            &mut self,
            _buffer: &[u8],
        ) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "stdout consumer closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(
            &mut self,
            _buffer: &[u8],
        ) -> io::Result<usize> {
            Err(io::Error::other("disk full"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn write_output_flushes_written_output() {
        let mut writer = FlushTrackingWriter::new();

        write_output(&mut writer, "desktop summary\n").unwrap();

        assert_eq!(String::from_utf8(writer.written_bytes).unwrap(), "desktop summary\n");
        assert!(writer.flushed);
    }

    #[test]
    fn write_output_treats_broken_pipe_as_a_non_fatal_close() {
        write_output(&mut BrokenPipeWriter, "desktop summary\n").unwrap();
    }

    #[test]
    fn write_output_reports_non_broken_pipe_failures() {
        let write_error = write_output(&mut FailingWriter, "desktop summary\n").unwrap_err();

        assert_eq!(format!("{write_error}"), "app-desktop could not write output: disk full");
    }

    #[test]
    fn build_launch_plan_for_selected_rom_file_paths_supports_combined_html_and_bitmap_overrides() {
        let temporary_repository_root = create_temporary_repository_layout("combined-launch-plan");
        let working_directory = temporary_repository_root.join("dolrus");
        let rom_file_path = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("Golden Sun.gba");
        let html_output_file_path = temporary_repository_root
            .join("captures")
            .join("desktop-session.html");
        let bitmap_output_file_path = temporary_repository_root
            .join("captures")
            .join("desktop-session.bmp");

        let launch_plan = build_launch_plan_for_selected_rom_file_paths(
            &working_directory,
            &[rom_file_path.clone()],
            false,
            Some(html_output_file_path.as_path()),
            Some(bitmap_output_file_path.as_path()),
        )
        .unwrap();

        assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture);
        assert_eq!(launch_plan.html_viewer_output_file_path(), Some(html_output_file_path.as_path()));
        assert_eq!(launch_plan.bitmap_output_file_path(), Some(bitmap_output_file_path.as_path()));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_launch_plan_for_selected_rom_file_paths_defaults_to_combined_html_and_bitmap_artifacts() {
        let temporary_repository_root = create_temporary_repository_layout("default-combined-launch-plan");
        let working_directory = temporary_repository_root.join("dolrus");
        let rom_file_path = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("Golden Sun.gba");
        let default_html_output_file_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gba-session.html");
        let default_bitmap_output_file_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gba-session.bmp");

        let launch_plan = build_launch_plan_for_selected_rom_file_paths(&working_directory, &[rom_file_path], false, None, None).unwrap();

        assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture);
        assert_eq!(launch_plan.html_viewer_output_file_path(), Some(default_html_output_file_path.as_path()));
        assert_eq!(launch_plan.bitmap_output_file_path(), Some(default_bitmap_output_file_path.as_path()));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn open_launch_plan_render_output_prefers_the_html_viewer_for_combined_outputs() {
        let temporary_repository_root = create_temporary_repository_layout("combined-render-output-open");
        let working_directory = temporary_repository_root.join("dolrus");
        let html_output_file_path = temporary_repository_root
            .join("captures")
            .join("desktop-session.html");
        let bitmap_output_file_path = temporary_repository_root
            .join("captures")
            .join("desktop-session.bmp");
        let launch_plan = build_launch_plan_for_selected_rom_file_paths(
            &working_directory,
            &[temporary_repository_root
                .join("game_library")
                .join("gba")
                .join("Golden Sun.gba")],
            false,
            Some(html_output_file_path.as_path()),
            Some(bitmap_output_file_path.as_path()),
        )
        .unwrap();

        let open_result = open_launch_plan_render_output(
            &working_directory,
            Path::new("C:/Projects/Dolrus/dolrus/target/debug/app-desktop.exe"),
            &launch_plan,
            |launch_working_directory, html_viewer_file_path| {
                assert_eq!(launch_working_directory, working_directory.as_path());
                assert_eq!(html_viewer_file_path, html_output_file_path.as_path());
                Ok(html_output_file_path.clone())
            },
            |_current_executable_path, _launch_plan| panic!("combined desktop launches should not auto-open the native bitmap viewer process"),
        );

        assert_eq!(
            open_result,
            AppDesktopGbaViewerOpenStatus::Opened {
                viewer_kind_label: "html",
                command_line: format!("browser-open path={}", html_output_file_path.display()),
            }
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn open_launch_plan_render_output_falls_back_to_the_bitmap_viewer_when_combined_browser_open_fails() {
        let temporary_repository_root = create_temporary_repository_layout("combined-render-output-fallback");
        let working_directory = temporary_repository_root.join("dolrus");
        let html_output_file_path = temporary_repository_root
            .join("captures")
            .join("desktop-session.html");
        let bitmap_output_file_path = temporary_repository_root
            .join("captures")
            .join("desktop-session.bmp");
        let launch_plan = build_launch_plan_for_selected_rom_file_paths(
            &working_directory,
            &[temporary_repository_root
                .join("game_library")
                .join("gba")
                .join("Golden Sun.gba")],
            false,
            Some(html_output_file_path.as_path()),
            Some(bitmap_output_file_path.as_path()),
        )
        .unwrap();

        let open_result = open_launch_plan_render_output(
            &working_directory,
            Path::new("C:/Projects/Dolrus/dolrus/target/debug/app-desktop.exe"),
            &launch_plan,
            |_launch_working_directory, _html_viewer_file_path| Err(DolrusError::new("browser unavailable")),
            |_current_executable_path, received_launch_plan| {
                assert_eq!(received_launch_plan, &launch_plan);
                Ok("bitmap-viewer path=C:/Projects/Dolrus/captures/desktop-session.bmp".to_owned())
            },
        );

        assert_eq!(
            open_result,
            AppDesktopGbaViewerOpenStatus::OpenedWithFallback {
                viewer_kind_label: "bitmap",
                fallback_from_viewer_kind_label: "html",
                fallback_failure_message: "browser unavailable".to_owned(),
                command_line: "bitmap-viewer path=C:/Projects/Dolrus/captures/desktop-session.bmp".to_owned(),
            }
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-main-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
        fs::write(
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            [0u8; 16],
        )
        .unwrap();
        fs::write(
            temporary_repository_root
                .join("game_library")
                .join("gba")
                .join("Golden Sun.gba"),
            [0xEA, 0x00, 0x00, 0x00],
        )
        .unwrap();

        temporary_repository_root
    }
}
