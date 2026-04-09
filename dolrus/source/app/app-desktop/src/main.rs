use std::io::{self, IsTerminal as _, Write};
use std::path::{Path, PathBuf};

use app_desktop::{
    AppDesktopCommand, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaOpenTarget, build_gba_open_launch_plan,
    execute_gba_launch_plan_and_format_output, execute_gba_launch_plan_through_headless_bridge, format_app_desktop_help_text,
    format_gba_browse_status_surface_opened, format_gba_failure_surface_opened, format_gba_failure_surface_written, load_gba_game_library_browse_catalog,
    resolve_direct_gba_rom_file_path, run_interactive_gba_browse_open_session, write_gba_browse_status_surface, write_gba_failure_surface,
};
use app_gba_game_library::resolve_game_library_gba_rom_query;
use common_errors::DolrusError;
use platform_browser_launch::open_html_viewer_file_path_in_default_browser;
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

    run_app_desktop_with_arguments_and_working_directory_and_io(
        arguments,
        &working_directory,
        output_writer,
        io::stdin().is_terminal(),
        read_gba_browse_selection_from_stdin,
        pick_gba_rom_file_paths,
        pick_gba_rom_file_path,
        execute_gba_launch_plan_through_headless_bridge,
        write_gba_browse_status_surface,
        write_gba_failure_surface,
        open_html_viewer_file_path_in_default_browser,
    )
}

fn run_app_desktop_with_arguments_and_working_directory_and_io<
    OutputWriter,
    BrowseSelectionReader,
    NoArgumentRomFilesPicker,
    BrowseRomFilePicker,
    HeadlessBridgeExecutor,
    BrowseStatusSurfaceWriter,
    FailureSurfaceWriter,
    HtmlViewerOpener,
>(
    arguments: &[String],
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    standard_input_is_terminal: bool,
    browse_selection_reader: BrowseSelectionReader,
    no_argument_rom_files_picker: NoArgumentRomFilesPicker,
    browse_rom_file_picker: BrowseRomFilePicker,
    headless_bridge_executor: HeadlessBridgeExecutor,
    browse_status_surface_writer: BrowseStatusSurfaceWriter,
    failure_surface_writer: FailureSurfaceWriter,
    html_viewer_opener: HtmlViewerOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    BrowseSelectionReader: FnOnce() -> Result<String, DolrusError>,
    NoArgumentRomFilesPicker: FnOnce(&Path) -> Result<Option<Vec<PathBuf>>, DolrusError>,
    BrowseRomFilePicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BrowseStatusSurfaceWriter: FnOnce(&Path, &app_desktop::AppDesktopGbaBrowseCatalog) -> Result<PathBuf, DolrusError>,
    FailureSurfaceWriter: Fn(&Path, &AppDesktopGbaFailureSurfaceSpec) -> Result<PathBuf, DolrusError>,
    HtmlViewerOpener: Fn(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let parsed_command = AppDesktopCommand::parse(arguments).map_err(|error| {
        report_gba_failure_surface_and_wrap_error(
            arguments,
            working_directory,
            output_writer,
            "argument parsing",
            error,
            None,
            &[],
            None,
            &failure_surface_writer,
            &html_viewer_opener,
        )
    })?;

    match parsed_command {
        AppDesktopCommand::HelpRequested => write_output(output_writer, &format_app_desktop_help_text()),
        AppDesktopCommand::BrowseGbaGameLibrary => {
            if let Some(selected_rom_file_paths) = no_argument_rom_files_picker(working_directory)? {
                return execute_selected_rom_file_paths_and_write_output(
                    arguments,
                    working_directory,
                    output_writer,
                    &selected_rom_file_paths,
                    None,
                    None,
                    headless_bridge_executor,
                    &failure_surface_writer,
                    &html_viewer_opener,
                );
            }

            let browse_catalog = load_gba_game_library_browse_catalog(working_directory).map_err(|error| {
                report_gba_failure_surface_and_wrap_error(
                    arguments,
                    working_directory,
                    output_writer,
                    "browse catalog load",
                    error,
                    None,
                    &[],
                    None,
                    &failure_surface_writer,
                    &html_viewer_opener,
                )
            })?;

            if !standard_input_is_terminal {
                return write_opened_browse_status_surface_output(
                    arguments,
                    working_directory,
                    output_writer,
                    &browse_catalog,
                    browse_status_surface_writer,
                    &failure_surface_writer,
                    &html_viewer_opener,
                );
            }

            run_interactive_gba_browse_open_session(
                working_directory,
                output_writer,
                &browse_catalog,
                browse_selection_reader,
                browse_rom_file_picker,
                headless_bridge_executor,
                &html_viewer_opener,
            )
            .map_err(|error| {
                report_gba_failure_surface_and_wrap_error(
                    arguments,
                    working_directory,
                    output_writer,
                    "browse/open session",
                    error,
                    Some(&browse_catalog),
                    &[],
                    None,
                    &failure_surface_writer,
                    &html_viewer_opener,
                )
            })
        }
        AppDesktopCommand::OpenGbaRoms {
            open_targets,
            html_viewer_output_file_path,
        } => {
            let selected_rom_file_paths = open_targets
                .iter()
                .enumerate()
                .map(|(console_index, open_target)| resolve_gba_open_target_to_rom_file_path(working_directory, console_index, open_target))
                .collect::<Result<Vec<_>, DolrusError>>()
                .map_err(|error| {
                    report_gba_failure_surface_and_wrap_error(
                        arguments,
                        working_directory,
                        output_writer,
                        "launch target resolution",
                        error,
                        None,
                        &[],
                        None,
                        &failure_surface_writer,
                        &html_viewer_opener,
                    )
                })?;

            execute_selected_rom_file_paths_and_write_output(
                arguments,
                working_directory,
                output_writer,
                &selected_rom_file_paths,
                html_viewer_output_file_path.as_deref(),
                None,
                headless_bridge_executor,
                &failure_surface_writer,
                &html_viewer_opener,
            )
        }
    }
}

fn execute_selected_rom_file_paths_and_write_output<OutputWriter, HeadlessBridgeExecutor, FailureSurfaceWriter, HtmlViewerOpener>(
    arguments: &[String],
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    selected_rom_file_paths: &[PathBuf],
    html_viewer_output_file_path: Option<&Path>,
    browse_catalog: Option<&app_desktop::AppDesktopGbaBrowseCatalog>,
    headless_bridge_executor: HeadlessBridgeExecutor,
    failure_surface_writer: &FailureSurfaceWriter,
    html_viewer_opener: &HtmlViewerOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    FailureSurfaceWriter: Fn(&Path, &AppDesktopGbaFailureSurfaceSpec) -> Result<PathBuf, DolrusError>,
    HtmlViewerOpener: Fn(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let launch_plan = build_gba_open_launch_plan(working_directory, selected_rom_file_paths, html_viewer_output_file_path).map_err(|error| {
        report_gba_failure_surface_and_wrap_error(
            arguments,
            working_directory,
            output_writer,
            "launch plan build",
            error,
            browse_catalog,
            selected_rom_file_paths,
            None,
            failure_surface_writer,
            html_viewer_opener,
        )
    })?;

    let formatted_launch_output = execute_gba_launch_plan_and_format_output(working_directory, &launch_plan, headless_bridge_executor, html_viewer_opener)
        .map_err(|error| {
            report_gba_failure_surface_and_wrap_error(
                arguments,
                working_directory,
                output_writer,
                "launch execution",
                error,
                browse_catalog,
                selected_rom_file_paths,
                Some(&launch_plan),
                failure_surface_writer,
                html_viewer_opener,
            )
        })?;

    write_output(output_writer, &formatted_launch_output)
}

fn write_opened_browse_status_surface_output<OutputWriter, BrowseStatusSurfaceWriter, FailureSurfaceWriter, HtmlViewerOpener>(
    arguments: &[String],
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    browse_catalog: &app_desktop::AppDesktopGbaBrowseCatalog,
    browse_status_surface_writer: BrowseStatusSurfaceWriter,
    failure_surface_writer: &FailureSurfaceWriter,
    html_viewer_opener: &HtmlViewerOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    BrowseStatusSurfaceWriter: FnOnce(&Path, &app_desktop::AppDesktopGbaBrowseCatalog) -> Result<PathBuf, DolrusError>,
    FailureSurfaceWriter: Fn(&Path, &AppDesktopGbaFailureSurfaceSpec) -> Result<PathBuf, DolrusError>,
    HtmlViewerOpener: Fn(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let browse_status_surface_file_path = browse_status_surface_writer(working_directory, browse_catalog).map_err(|error| {
        report_gba_failure_surface_and_wrap_error(
            arguments,
            working_directory,
            output_writer,
            "browse surface write",
            error,
            Some(browse_catalog),
            &[],
            None,
            failure_surface_writer,
            html_viewer_opener,
        )
    })?;

    let opened_html_surface_file_path = html_viewer_opener(working_directory, &browse_status_surface_file_path).map_err(|error| {
        report_gba_failure_surface_and_wrap_error(
            arguments,
            working_directory,
            output_writer,
            "browse surface open",
            error,
            Some(browse_catalog),
            &[],
            None,
            failure_surface_writer,
            html_viewer_opener,
        )
    })?;

    write_output(
        output_writer,
        &format_gba_browse_status_surface_opened(browse_catalog, &opened_html_surface_file_path),
    )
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

fn report_gba_failure_surface_and_wrap_error<OutputWriter, FailureSurfaceWriter, HtmlViewerOpener>(
    arguments: &[String],
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    failure_phase: &str,
    original_error: DolrusError,
    browse_catalog: Option<&app_desktop::AppDesktopGbaBrowseCatalog>,
    attempted_rom_file_paths: &[PathBuf],
    attempted_launch_plan: Option<&AppDesktopGbaLaunchPlan>,
    failure_surface_writer: &FailureSurfaceWriter,
    html_viewer_opener: &HtmlViewerOpener,
) -> DolrusError
where
    OutputWriter: Write,
    FailureSurfaceWriter: Fn(&Path, &AppDesktopGbaFailureSurfaceSpec) -> Result<PathBuf, DolrusError>,
    HtmlViewerOpener: Fn(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
        arguments,
        failure_phase,
        original_error.message(),
        attempted_rom_file_paths.to_vec(),
        attempted_launch_plan.cloned(),
        browse_catalog
            .cloned()
            .or_else(|| load_gba_game_library_browse_catalog(working_directory).ok()),
    );

    match failure_surface_writer(working_directory, &failure_surface_spec) {
        Ok(written_failure_surface_file_path) => match html_viewer_opener(working_directory, &written_failure_surface_file_path) {
            Ok(opened_failure_surface_file_path) => {
                let summary_output = format!(
                    "\n{}",
                    format_gba_failure_surface_opened(&failure_surface_spec, &opened_failure_surface_file_path)
                );

                if let Err(output_error) = write_output(output_writer, &summary_output) {
                    return DolrusError::new(format!(
                        "{}; a browser-backed GBA failure surface was opened at '{}' but app-desktop could not report it through stdout: {}",
                        original_error.message(),
                        opened_failure_surface_file_path.display(),
                        output_error.message(),
                    ));
                }

                DolrusError::new(format!(
                    "{}; a browser-backed GBA failure surface was opened at '{}'",
                    original_error.message(),
                    opened_failure_surface_file_path.display(),
                ))
            }
            Err(open_error) => {
                let summary_output = format!(
                    "\n{}",
                    format_gba_failure_surface_written(&failure_surface_spec, &written_failure_surface_file_path)
                );

                if let Err(output_error) = write_output(output_writer, &summary_output) {
                    return DolrusError::new(format!(
                        "{}; a browser-backed GBA failure surface was written to '{}' but could not be opened automatically: {}; app-desktop also could not report the written surface through stdout: {}",
                        original_error.message(),
                        written_failure_surface_file_path.display(),
                        open_error.message(),
                        output_error.message(),
                    ));
                }

                DolrusError::new(format!(
                    "{}; a browser-backed GBA failure surface was written to '{}' but could not be opened automatically: {}",
                    original_error.message(),
                    written_failure_surface_file_path.display(),
                    open_error.message(),
                ))
            }
        },
        Err(write_error) => DolrusError::new(format!(
            "{}; additionally app-desktop could not write the browser-backed GBA failure surface: {}",
            original_error.message(),
            write_error.message(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use app_desktop::{AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan};
    use common_errors::DolrusError;

    use super::run_app_desktop_with_arguments_and_working_directory_and_io;

    #[test]
    fn run_app_desktop_with_no_arguments_can_browse_and_exit_without_launching() {
        let temporary_repository_root = create_temporary_repository_layout("browse-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &mut output_buffer,
            true,
            || Ok("q".to_owned()),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_working_directory, _browse_catalog| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-browse.html")),
            |_working_directory, _failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec| {
                Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-failure.html"))
            },
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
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
            |_working_directory, _browse_catalog| panic!("browse status surface should not be written for explicit launches"),
            |_working_directory, _failure_surface_spec| panic!("failure surface should not be written for successful explicit launches"),
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(
                    html_viewer_file_path,
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.html")
                        .as_path()
                );
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.html"))
            },
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nlaunch-console console=0"));
        assert!(formatted_output.contains("\nlaunch-console console=1"));
        assert!(formatted_output.contains("\nheadless-launch cargo run -q -p app-headless -- gba-linked-run --gba-count 2"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 2."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_missing_direct_rom_files_reports_the_resolved_path() {
        let temporary_repository_root = create_temporary_repository_layout("open-missing-direct-rom");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let mut output_buffer = Vec::new();

        let error = run_app_desktop_with_arguments_and_working_directory_and_io(
            &["--open-gba-rom-file".to_owned(), "missing.gba".to_owned()],
            &nested_working_directory,
            &mut output_buffer,
            true,
            || Ok(String::new()),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_working_directory, _browse_catalog| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-browse.html")),
            |_working_directory, _failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec| {
                Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-failure.html"))
            },
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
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
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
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
            |_working_directory, _browse_catalog| panic!("browse status surface should not be written for terminal browse"),
            |_working_directory, _failure_surface_spec| panic!("failure surface should not be written for successful terminal browse launches"),
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(
                    html_viewer_file_path,
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.html")
                        .as_path()
                );
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.html"))
            },
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("type 'pick' to choose a ROM file"));
        assert!(formatted_output.contains("\nDolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 2."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_no_arguments_can_launch_a_native_picker_selection() {
        let temporary_repository_root = create_temporary_repository_layout("browse-picker-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let direct_rom_directory = temporary_repository_root.join("external-roms");
        let direct_rom_file_path = direct_rom_directory.join("Metroid Fusion.gba");

        fs::create_dir_all(&direct_rom_directory).unwrap();
        fs::write(&direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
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
            |_working_directory, _browse_catalog| panic!("browse status surface should not be written for picker launches"),
            |_working_directory, _failure_surface_spec| panic!("failure surface should not be written for successful picker launches"),
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(
                    html_viewer_file_path,
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.html")
                        .as_path()
                );
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.html"))
            },
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("headless-output\nPublished frames: 1."));
        assert!(!formatted_output.contains("Dolrus desktop GBA browse catalog."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_no_arguments_can_launch_a_native_multi_picker_selection_without_terminal_browse() {
        let temporary_repository_root = create_temporary_repository_layout("browse-multi-picker-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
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
            |_working_directory, _browse_catalog| panic!("browse status surface should not be written for multi-picker launches"),
            |_working_directory, _failure_surface_spec| panic!("failure surface should not be written for successful multi-picker launches"),
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(
                    html_viewer_file_path,
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.html")
                        .as_path()
                );
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.html"))
            },
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nlaunch-console console=0"));
        assert!(formatted_output.contains("\nlaunch-console console=1"));
        assert!(!formatted_output.contains("Dolrus desktop GBA browse catalog."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_no_arguments_opens_a_browser_backed_browse_surface_when_picker_is_canceled_without_a_terminal() {
        let temporary_repository_root = create_temporary_repository_layout("browse-no-terminal-cancel");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &mut output_buffer,
            false,
            || panic!("terminal browse input should not be requested"),
            |_working_directory| Ok(None),
            |_working_directory| panic!("browse picker fallback should not be requested"),
            |_working_directory, _launch_plan| Ok(String::new()),
            |working_directory, browse_catalog| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(browse_catalog.rom_entries().len(), 1);
                assert_eq!(browse_catalog.rom_entries()[0].cartridge_rom_file_path(), rom_file_path.as_path());
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-browse.html"))
            },
            |_working_directory, _failure_surface_spec| panic!("failure surface should not be written for successful browse surface open"),
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(
                    html_viewer_file_path,
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-browse.html")
                        .as_path()
                );
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-browse.html"))
            },
        )
        .unwrap();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA browse surface opened."));
        assert!(formatted_output.contains("\nGBA ROMs: 1."));
        assert!(formatted_output.contains("\nhtml-browse-surface path="));
        assert!(formatted_output.contains("\nbrowse-surface-status opened-in-default-browser"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert!(formatted_output.ends_with("No GBA launch requested."));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_explicit_open_failure_opens_a_browser_backed_failure_surface() {
        let temporary_repository_root = create_temporary_repository_layout("open-failure-surface");
        let nested_working_directory = temporary_repository_root.join("dolrus");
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
            &mut output_buffer,
            false,
            || panic!("terminal browse input should not be requested"),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Err(DolrusError::new("simulated headless bridge failure")),
            |_working_directory, _browse_catalog| panic!("browse status surface should not be written for explicit launch failures"),
            |working_directory, failure_surface_spec| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(failure_surface_spec.failure_phase(), "launch execution");
                assert!(
                    failure_surface_spec
                        .failure_message()
                        .contains("simulated headless bridge failure")
                );
                assert_eq!(failure_surface_spec.attempted_rom_file_paths(), &[direct_rom_file_path.clone()]);
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-failure.html"))
            },
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(
                    html_viewer_file_path,
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-failure.html")
                        .as_path()
                );
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-failure.html"))
            },
        )
        .unwrap_err();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA failure surface opened."));
        assert!(formatted_output.contains("\nFailure phase: launch execution."));
        assert!(formatted_output.contains("\nfailure-surface-status opened-in-default-browser"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop -- --open-gba-rom-file"));
        assert!(
            error
                .message()
                .contains("a browser-backed GBA failure surface was opened")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_browse_surface_open_failure_writes_a_manual_open_failure_surface() {
        let temporary_repository_root = create_temporary_repository_layout("browse-surface-open-failure");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let mut output_buffer = Vec::new();
        let error = run_app_desktop_with_arguments_and_working_directory_and_io(
            &[],
            &nested_working_directory,
            &mut output_buffer,
            false,
            || panic!("terminal browse input should not be requested"),
            |_working_directory| Ok(None),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |working_directory, browse_catalog| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(browse_catalog.rom_entries().len(), 1);
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-browse.html"))
            },
            |working_directory, failure_surface_spec| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(failure_surface_spec.failure_phase(), "browse surface open");
                assert!(
                    failure_surface_spec
                        .failure_message()
                        .contains("simulated browser launch failure")
                );
                assert_eq!(
                    failure_surface_spec
                        .browse_catalog()
                        .unwrap()
                        .rom_entries()
                        .len(),
                    1
                );
                Ok(temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-failure.html"))
            },
            |working_directory, html_viewer_file_path| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                if html_viewer_file_path.ends_with("app-desktop-gba-browse.html") {
                    return Err(DolrusError::new("simulated browser launch failure"));
                }

                assert_eq!(
                    html_viewer_file_path,
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-failure.html")
                        .as_path()
                );
                Err(DolrusError::new("simulated browser launch failure"))
            },
        )
        .unwrap_err();
        let formatted_output = String::from_utf8(output_buffer).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA failure surface written."));
        assert!(formatted_output.contains("\nFailure phase: browse surface open."));
        assert!(formatted_output.contains("\nfailure-surface-status manual-open-required"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop --"));
        assert!(
            error
                .message()
                .contains("browser-backed GBA failure surface was written")
        );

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
