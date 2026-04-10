use std::io::{self, Write};
use std::path::{Path, PathBuf};

use app_gba_game_library::resolve_game_library_gba_rom_query;
use app_tas_studio::{
    AppDesktopCommand, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaOpenTarget, build_gba_open_launch_plan,
    execute_gba_launch_plan_and_format_output, execute_gba_launch_plan_through_headless_bridge, format_app_desktop_help_text, format_gba_failure_report,
    load_gba_game_library_browse_catalog, resolve_direct_gba_rom_file_path, show_app_desktop_main_window_in_native_window,
    show_gba_bitmap_capture_in_native_viewer, spawn_gba_bitmap_viewer_process,
};
use common_errors::DolrusError;

fn main() {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let mut standard_output = io::stdout();

    match run_app_tas_studio(&arguments, &mut standard_output) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("Dolrus TAS Studio run failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_app_tas_studio<OutputWriter>(
    arguments: &[String],
    output_writer: &mut OutputWriter,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
{
    let working_directory =
        std::env::current_dir().map_err(|error| DolrusError::new(format!("app-tas-studio could not determine the current working directory: {error}")))?;
    let current_executable_path =
        std::env::current_exe().map_err(|error| DolrusError::new(format!("app-tas-studio could not determine its current executable path: {error}")))?;

    run_app_tas_studio_with_arguments_and_working_directory_and_io(
        arguments,
        &working_directory,
        &current_executable_path,
        output_writer,
        execute_gba_launch_plan_through_headless_bridge,
        spawn_gba_bitmap_viewer_process,
        show_gba_bitmap_capture_in_native_viewer,
        show_app_desktop_main_window_in_native_window,
    )
}

fn run_app_tas_studio_with_arguments_and_working_directory_and_io<
    OutputWriter,
    HeadlessBridgeExecutor,
    BitmapViewerProcessSpawner,
    BitmapViewerWindowOpener,
    MainWindowOpener,
>(
    arguments: &[String],
    working_directory: &Path,
    current_executable_path: &Path,
    output_writer: &mut OutputWriter,
    headless_bridge_executor: HeadlessBridgeExecutor,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
    bitmap_viewer_window_opener: BitmapViewerWindowOpener,
    main_window_opener: MainWindowOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerWindowOpener: FnOnce(&Path) -> Result<(), DolrusError>,
    MainWindowOpener: FnOnce(&Path) -> Result<(), DolrusError>,
{
    let parsed_command = AppDesktopCommand::parse(arguments)
        .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "argument parsing", error, None, &[], None))?;

    match parsed_command {
        AppDesktopCommand::HelpRequested => write_output(output_writer, &format_app_desktop_help_text()),
        AppDesktopCommand::ViewGbaBitmapCapture { bitmap_file_path } => bitmap_viewer_window_opener(&bitmap_file_path)
            .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "native bitmap viewer", error, None, &[], None)),
        AppDesktopCommand::OpenMainWindow => main_window_opener(working_directory)
            .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "native main window", error, None, &[], None)),
        AppDesktopCommand::OpenGbaRoms {
            open_targets,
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
                bitmap_output_file_path.as_deref(),
                None,
                headless_bridge_executor,
                bitmap_viewer_process_spawner,
            )
        }
    }
}

fn execute_selected_rom_file_paths_and_write_output<OutputWriter, HeadlessBridgeExecutor, BitmapViewerProcessSpawner>(
    arguments: &[String],
    working_directory: &Path,
    current_executable_path: &Path,
    output_writer: &mut OutputWriter,
    selected_rom_file_paths: &[PathBuf],
    bitmap_output_file_path: Option<&Path>,
    browse_catalog: Option<&app_tas_studio::AppDesktopGbaBrowseCatalog>,
    headless_bridge_executor: HeadlessBridgeExecutor,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
{
    let launch_plan = build_gba_open_launch_plan(working_directory, selected_rom_file_paths, bitmap_output_file_path).map_err(|error| {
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
        bitmap_viewer_process_spawner(current_executable_path, launch_plan)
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
        .map_err(|error| DolrusError::new(format!("app-tas-studio could not write output: {error}")))
}

fn report_gba_failure_and_wrap_error<OutputWriter>(
    arguments: &[String],
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    failure_phase: &str,
    original_error: DolrusError,
    browse_catalog: Option<&app_tas_studio::AppDesktopGbaBrowseCatalog>,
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
            "{original_message}; additionally app-tas-studio could not report the failure through stdout: {}",
            output_error.message(),
        ));
    }

    DolrusError::new(original_message)
}
