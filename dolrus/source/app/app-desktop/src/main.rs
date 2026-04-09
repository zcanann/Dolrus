use std::io::{self, IsTerminal as _, Write};
use std::path::{Path, PathBuf};

use app_desktop::{
    AppDesktopCommand, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaOpenTarget, build_gba_open_launch_plan,
    execute_gba_launch_plan_and_format_output, execute_gba_launch_plan_through_headless_bridge, format_app_desktop_help_text, format_gba_browse_catalog,
    format_gba_failure_report, load_gba_game_library_browse_catalog, resolve_direct_gba_rom_file_path, run_interactive_gba_browse_open_session,
    show_gba_bitmap_capture_in_native_viewer, spawn_gba_bitmap_viewer_process,
};
use app_gba_game_library::resolve_game_library_gba_rom_query;
use common_errors::DolrusError;
use platform_file_dialog::{pick_gba_rom_file_path, pick_gba_rom_file_paths};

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
        io::stdin().is_terminal(),
        read_gba_browse_selection_from_stdin,
        pick_gba_rom_file_paths,
        pick_gba_rom_file_path,
        execute_gba_launch_plan_through_headless_bridge,
        spawn_gba_bitmap_viewer_process,
        show_gba_bitmap_capture_in_native_viewer,
    )
}

fn run_app_desktop_with_arguments_and_working_directory_and_io<
    OutputWriter,
    BrowseSelectionReader,
    NoArgumentRomFilesPicker,
    BrowseRomFilePicker,
    HeadlessBridgeExecutor,
    BitmapViewerProcessSpawner,
    BitmapViewerWindowOpener,
>(
    arguments: &[String],
    working_directory: &Path,
    current_executable_path: &Path,
    output_writer: &mut OutputWriter,
    standard_input_is_terminal: bool,
    browse_selection_reader: BrowseSelectionReader,
    no_argument_rom_files_picker: NoArgumentRomFilesPicker,
    browse_rom_file_picker: BrowseRomFilePicker,
    headless_bridge_executor: HeadlessBridgeExecutor,
    bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
    bitmap_viewer_window_opener: BitmapViewerWindowOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    BrowseSelectionReader: FnOnce() -> Result<String, DolrusError>,
    NoArgumentRomFilesPicker: FnOnce(&Path) -> Result<Option<Vec<PathBuf>>, DolrusError>,
    BrowseRomFilePicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerProcessSpawner: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapViewerWindowOpener: FnOnce(&Path) -> Result<(), DolrusError>,
{
    let parsed_command = AppDesktopCommand::parse(arguments)
        .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "argument parsing", error, None, &[], None))?;

    match parsed_command {
        AppDesktopCommand::HelpRequested => write_output(output_writer, &format_app_desktop_help_text()),
        AppDesktopCommand::ViewGbaBitmapCapture { bitmap_file_path } => bitmap_viewer_window_opener(&bitmap_file_path)
            .map_err(|error| report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "native bitmap viewer", error, None, &[], None)),
        AppDesktopCommand::BrowseGbaGameLibrary => {
            if let Some(selected_rom_file_paths) = no_argument_rom_files_picker(working_directory)? {
                return execute_selected_rom_file_paths_and_write_output(
                    arguments,
                    working_directory,
                    current_executable_path,
                    output_writer,
                    &selected_rom_file_paths,
                    None,
                    None,
                    headless_bridge_executor,
                    bitmap_viewer_process_spawner,
                );
            }

            let browse_catalog = load_gba_game_library_browse_catalog(working_directory).map_err(|error| {
                report_gba_failure_and_wrap_error(arguments, working_directory, output_writer, "browse catalog load", error, None, &[], None)
            })?;

            if !standard_input_is_terminal {
                return write_output(
                    output_writer,
                    &format!("{}\nNo GBA launch requested.", format_gba_browse_catalog(&browse_catalog)),
                );
            }

            run_interactive_gba_browse_open_session(
                working_directory,
                output_writer,
                &browse_catalog,
                browse_selection_reader,
                browse_rom_file_picker,
                headless_bridge_executor,
                |launch_plan| bitmap_viewer_process_spawner(current_executable_path, launch_plan),
            )
            .map_err(|error| {
                report_gba_failure_and_wrap_error(
                    arguments,
                    working_directory,
                    output_writer,
                    "browse/open session",
                    error,
                    Some(&browse_catalog),
                    &[],
                    None,
                )
            })
        }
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
    browse_catalog: Option<&app_desktop::AppDesktopGbaBrowseCatalog>,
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

fn read_gba_browse_selection_from_stdin() -> Result<String, DolrusError> {
    if !io::stdin().is_terminal() {
        return Ok(String::new());
    }

    let mut browse_selection_input = String::new();
    io::stdin()
        .read_line(&mut browse_selection_input)
        .map_err(|error| DolrusError::new(format!("app-desktop could not read the no-argument browse/open selection from stdin: {error}")))?;
    Ok(browse_selection_input)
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use app_desktop::AppDesktopGbaLaunchPlan;
    use common_errors::DolrusError;

    use super::run_app_desktop_with_arguments_and_working_directory_and_io;

    #[test]
    fn run_app_desktop_with_no_arguments_can_browse_and_exit_without_launching() {
        let temporary_repository_root = create_temporary_repository_layout("browse-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            true,
            || Ok("q".to_owned()),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_received_current_executable_path, _launch_plan| Ok(String::new()),
            |_bitmap_file_path| Ok(()),
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("\ngba-rom-entry index=0 file=Golden Sun.gba save=missing"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert!(formatted_output.contains("\nNo GBA launch requested."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_mixed_open_targets_executes_the_headless_bridge_launch_plan() {
        let temporary_repository_root = create_temporary_repository_layout("open-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let direct_rom_directory = temporary_repository_root.join("external-roms");
        let second_rom_file_path = direct_rom_directory.join("Metroid Fusion.gba");

        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::create_dir_all(&direct_rom_directory).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[
                "--open-game-library-gba-rom".to_owned(),
                "Golden".to_owned(),
                "--open-gba-rom-file".to_owned(),
                second_rom_file_path.display().to_string(),
            ],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            true,
            || Ok(String::new()),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |working_directory, launch_plan: &AppDesktopGbaLaunchPlan| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(launch_plan.console_launch_plans().len(), 2);
                assert_eq!(launch_plan.console_launch_plans()[0].cartridge_rom_file_path(), first_rom_file_path.as_path());
                assert_eq!(launch_plan.console_launch_plans()[1].cartridge_rom_file_path(), second_rom_file_path.as_path());
                assert_eq!(
                    launch_plan.console_launch_plans()[1].cartridge_save_output_file_path(),
                    direct_rom_directory.join("Metroid Fusion.sav").as_path()
                );
                Ok("Published frames: 2.".to_owned())
            },
            |received_current_executable_path, launch_plan: &AppDesktopGbaLaunchPlan| {
                assert_eq!(received_current_executable_path, current_executable_path.as_path());
                assert_eq!(
                    launch_plan.bitmap_output_file_path(),
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.bmp")
                        .as_path()
                );
                Ok("app-desktop.exe --view-gba-bitmap-file capture.bmp".to_owned())
            },
            |_bitmap_file_path| Ok(()),
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nbitmap-output path="));
        assert!(formatted_output.contains("\nlaunch-console console=0"));
        assert!(formatted_output.contains("\nlaunch-console console=1"));
        assert!(formatted_output.contains("\nheadless-launch cargo run -q -p app-headless -- gba-linked-run --gba-count 2"));
        assert!(formatted_output.contains("\nnative-viewer status=spawned"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 2."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_missing_direct_rom_files_reports_the_resolved_path() {
        let temporary_repository_root = create_temporary_repository_layout("open-missing-direct-rom");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let mut output_buffer = Vec::new();

        let error = run_app_desktop_with_arguments_and_working_directory_and_io(
            &["--open-gba-rom-file".to_owned(), "missing.gba".to_owned()],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            true,
            || Ok(String::new()),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_received_current_executable_path, _launch_plan| Ok(String::new()),
            |_bitmap_file_path| Ok(()),
        )
        .unwrap_err();

        assert!(error.message().contains(&format!(
            "app-desktop could not open the direct GBA ROM file '{}' because it does not exist",
            nested_working_directory.join("missing.gba").display()
        )));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_no_arguments_can_launch_selected_browse_indexes() {
        let temporary_repository_root = create_temporary_repository_layout("browse-open-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            true,
            || Ok("0 1".to_owned()),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |working_directory, launch_plan: &AppDesktopGbaLaunchPlan| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(launch_plan.console_launch_plans().len(), 2);
                assert_eq!(launch_plan.console_launch_plans()[0].cartridge_rom_file_path(), first_rom_file_path.as_path());
                assert_eq!(launch_plan.console_launch_plans()[1].cartridge_rom_file_path(), second_rom_file_path.as_path());
                Ok("Published frames: 2.".to_owned())
            },
            |received_current_executable_path, _launch_plan| {
                assert_eq!(received_current_executable_path, current_executable_path.as_path());
                Ok("app-desktop.exe --view-gba-bitmap-file capture.bmp".to_owned())
            },
            |_bitmap_file_path| Ok(()),
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("type 'pick' to choose a ROM file"));
        assert!(formatted_output.contains("\nDolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nbitmap-output path="));
        assert!(formatted_output.contains("\nnative-viewer status=spawned"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 2."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_no_arguments_can_launch_a_native_picker_selection() {
        let temporary_repository_root = create_temporary_repository_layout("browse-picker-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let direct_rom_directory = temporary_repository_root.join("external-roms");
        let direct_rom_file_path = direct_rom_directory.join("Metroid Fusion.gba");

        fs::create_dir_all(&direct_rom_directory).unwrap();
        fs::write(&direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            true,
            || Ok("pick".to_owned()),
            |working_directory| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                Ok(Some(vec![direct_rom_file_path.clone()]))
            },
            |working_directory| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                Ok(Some(direct_rom_file_path.clone()))
            },
            |working_directory, launch_plan: &AppDesktopGbaLaunchPlan| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(launch_plan.console_launch_plans().len(), 1);
                assert_eq!(launch_plan.console_launch_plans()[0].cartridge_rom_file_path(), direct_rom_file_path.as_path());
                Ok("Published frames: 1.".to_owned())
            },
            |received_current_executable_path, _launch_plan| {
                assert_eq!(received_current_executable_path, current_executable_path.as_path());
                Ok("app-desktop.exe --view-gba-bitmap-file capture.bmp".to_owned())
            },
            |_bitmap_file_path| Ok(()),
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nbitmap-output path="));
        assert!(formatted_output.contains("\nnative-viewer status=spawned"));
        assert!(formatted_output.contains("headless-output\nPublished frames: 1."));
        assert!(!formatted_output.contains("Dolrus desktop GBA browse catalog."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_no_arguments_can_launch_a_native_multi_picker_selection_without_terminal_browse() {
        let temporary_repository_root = create_temporary_repository_layout("browse-multi-picker-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let direct_rom_directory = temporary_repository_root.join("external-roms");
        let first_rom_file_path = direct_rom_directory.join("Golden Sun.gba");
        let second_rom_file_path = direct_rom_directory.join("Metroid Fusion.gba");

        fs::create_dir_all(&direct_rom_directory).unwrap();
        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            false,
            || panic!("terminal browse input should not be requested"),
            |working_directory| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                Ok(Some(vec![first_rom_file_path.clone(), second_rom_file_path.clone()]))
            },
            |_working_directory| panic!("browse picker fallback should not be requested"),
            |working_directory, launch_plan: &AppDesktopGbaLaunchPlan| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(launch_plan.console_launch_plans().len(), 2);
                assert_eq!(launch_plan.console_launch_plans()[0].cartridge_rom_file_path(), first_rom_file_path.as_path());
                assert_eq!(launch_plan.console_launch_plans()[1].cartridge_rom_file_path(), second_rom_file_path.as_path());
                Ok("Published frames: 2.".to_owned())
            },
            |received_current_executable_path, _launch_plan| {
                assert_eq!(received_current_executable_path, current_executable_path.as_path());
                Ok("app-desktop.exe --view-gba-bitmap-file capture.bmp".to_owned())
            },
            |_bitmap_file_path| Ok(()),
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nlaunch-console console=0"));
        assert!(formatted_output.contains("\nlaunch-console console=1"));
        assert!(formatted_output.contains("\nnative-viewer status=spawned"));
        assert!(!formatted_output.contains("Dolrus desktop GBA browse catalog."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_no_arguments_reports_browse_guidance_when_picker_is_canceled_without_a_terminal() {
        let temporary_repository_root = create_temporary_repository_layout("browse-no-terminal-cancel");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            false,
            || panic!("terminal browse input should not be requested"),
            |_working_directory| Ok(None),
            |_working_directory| panic!("browse picker fallback should not be requested"),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_received_current_executable_path, _launch_plan| Ok(String::new()),
            |_bitmap_file_path| Ok(()),
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("\ngba-rom-entry index=0 file=Golden Sun.gba save=missing"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert!(formatted_output.contains("\nNo GBA launch requested."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_explicit_open_failure_reports_text_failure_guidance() {
        let temporary_repository_root = create_temporary_repository_layout("open-failure-report");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let direct_rom_directory = temporary_repository_root.join("external-roms");
        let direct_rom_file_path = direct_rom_directory.join("Golden Sun.gba");

        fs::create_dir_all(&direct_rom_directory).unwrap();
        fs::write(&direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        let error = run_app_desktop_with_arguments_and_working_directory_and_io(
            &[
                "--open-gba-rom-file".to_owned(),
                direct_rom_file_path.display().to_string(),
            ],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            false,
            || panic!("terminal browse input should not be requested"),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Err(DolrusError::new("simulated headless bridge failure")),
            |_received_current_executable_path, _launch_plan| Ok(String::new()),
            |_bitmap_file_path| Ok(()),
        )
        .unwrap_err();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA failure."));
        assert!(formatted_output.contains("\nFailure phase: launch execution."));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop -- --open-gba-rom-file"));
        assert!(formatted_output.contains("\ncopy-ready-command label=headless-launch command=cargo run -q -p app-headless -- gba-linked-run --gba-count 1"));
        assert!(formatted_output.contains(&format!("\nattempted-rom path={}", direct_rom_file_path.display())));
        assert_eq!(error.message(), "simulated headless bridge failure");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_argument_parse_failure_reports_repo_follow_up_commands() {
        let temporary_repository_root = create_temporary_repository_layout("argument-parse-failure");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        let error = run_app_desktop_with_arguments_and_working_directory_and_io(
            &["--unknown-option".to_owned()],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            false,
            || panic!("terminal browse input should not be requested"),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_received_current_executable_path, _launch_plan| Ok(String::new()),
            |_bitmap_file_path| Ok(()),
        )
        .unwrap_err();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA failure."));
        assert!(formatted_output.contains("\nFailure phase: argument parsing."));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop -- --unknown-option"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert_eq!(error.message(), "app-desktop does not recognize option '--unknown-option'");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_internal_bitmap_viewer_mode_opens_the_native_viewer() {
        let temporary_repository_root = create_temporary_repository_layout("viewer-mode");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let current_executable_path = nested_working_directory.join("app-desktop.exe");
        let bitmap_file_path = temporary_repository_root.join("captures").join("session.bmp");

        fs::create_dir_all(bitmap_file_path.parent().unwrap()).unwrap();
        fs::write(&bitmap_file_path, [0x42, 0x4D]).unwrap();

        let mut output_buffer = Vec::new();
        let mut opened_bitmap_file_path = None;
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[
                "--view-gba-bitmap-file".to_owned(),
                bitmap_file_path.display().to_string(),
            ],
            &nested_working_directory,
            &current_executable_path,
            &mut output_buffer,
            false,
            || panic!("viewer mode should not read terminal input"),
            |_working_directory| panic!("viewer mode should not open the no-argument picker"),
            |_working_directory| panic!("viewer mode should not open the browse picker"),
            |_working_directory, _launch_plan| panic!("viewer mode should not execute the headless bridge"),
            |_received_current_executable_path, _launch_plan| panic!("viewer mode should not spawn another viewer process"),
            |received_bitmap_file_path| {
                opened_bitmap_file_path = Some(received_bitmap_file_path.to_path_buf());
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(opened_bitmap_file_path.as_deref(), Some(bitmap_file_path.as_path()));
        assert_eq!(String::from_utf8(output_buffer).unwrap(), "");

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-main-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
        fs::write(
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            [0u8; 16],
        )
        .unwrap();

        temporary_repository_root
    }
}
