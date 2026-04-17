use std::io::{self, Write};
use std::path::{Path, PathBuf};

use app_desktop::{
    AppDesktopCommand, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaOpenTarget, AppDesktopGbaRenderOutputKind,
    AppDesktopGcWiiDiscDiagnosticsOptions, AppDesktopGcWiiDiscDiagnosticsPlan, build_gba_open_bitmap_launch_plan, build_gba_open_launch_plan,
    build_gc_wii_disc_diagnostics_plan, execute_gba_launch_plan_and_format_output, execute_gba_launch_plan_through_headless_bridge,
    execute_gc_wii_disc_diagnostics_through_headless_bridge, format_app_desktop_help_text, format_gba_failure_report, format_gc_wii_disc_diagnostics_execution,
    load_gba_game_library_browse_catalog, load_gc_wii_disc_diagnostics_manifest_for_plan, load_gc_wii_disc_diagnostics_summary,
    resolve_direct_gba_rom_file_path, show_app_desktop_main_window_in_native_window, show_gba_bitmap_capture_in_native_viewer, spawn_gba_bitmap_viewer_process,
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
    html_viewer_output_file_path: Option<&Path>,
    bitmap_output_file_path: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    if let Some(bitmap_output_file_path) = bitmap_output_file_path {
        return build_gba_open_bitmap_launch_plan(working_directory, selected_rom_file_paths, Some(bitmap_output_file_path));
    }

    build_gba_open_launch_plan(working_directory, selected_rom_file_paths, html_viewer_output_file_path)
}

fn open_launch_plan_render_output<HtmlViewerFileOpener, BitmapViewerProcessSpawner>(
    working_directory: &Path,
    current_executable_path: &Path,
    launch_plan: &AppDesktopGbaLaunchPlan,
    html_viewer_file_opener: HtmlViewerFileOpener,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
) -> Result<String, DolrusError>
where
    HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
{
    match launch_plan.render_output_kind() {
        AppDesktopGbaRenderOutputKind::HtmlViewer => {
            let opened_file_path = html_viewer_file_opener(working_directory, launch_plan.render_output_file_path())?;
            Ok(format!("browser-open path={}", opened_file_path.display()))
        }
        AppDesktopGbaRenderOutputKind::BitmapCapture => bitmap_viewer_process_spawner(current_executable_path, launch_plan),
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
    output_writer
        .write_all(output.as_bytes())
        .map_err(|error| DolrusError::new(format!("app-desktop could not write output: {error}")))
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
