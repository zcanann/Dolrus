use std::io::Write;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use crate::app_desktop_gba_rom_file_path::resolve_direct_gba_rom_file_path;
use crate::{
    AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, build_gba_open_launch_plan, execute_gba_launch_plan_and_format_output, format_gba_browse_catalog,
};

const DIRECT_ROM_FILE_SELECTION_PREFIXES: [&str; 2] = ["file=", "path="];
const NATIVE_ROM_FILE_PICKER_SELECTION_COMMANDS: [&str; 2] = ["pick", "browse-file"];

pub fn run_interactive_gba_browse_open_session<OutputWriter, BrowseSelectionReader, RomFilePicker, HeadlessBridgeExecutor, HtmlViewerOpener>(
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    browse_selection_reader: BrowseSelectionReader,
    rom_file_picker: RomFilePicker,
    headless_bridge_executor: HeadlessBridgeExecutor,
    html_viewer_opener: HtmlViewerOpener,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    BrowseSelectionReader: FnOnce() -> Result<String, DolrusError>,
    RomFilePicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    HtmlViewerOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    write_output(output_writer, &format_gba_browse_catalog(browse_catalog))?;

    let browse_prompt = if browse_catalog.rom_entries().is_empty() {
        "\nNo repo GBA ROMs are currently available in the game library. Type 'pick' to choose a ROM file, enter file=PATH, or 'q' to exit: "
    } else {
        "\nSelect one or more GBA ROM indexes to open, type 'pick' to choose a ROM file, enter comma-separated file=PATH entries, or 'q' to exit: "
    };

    write_output(output_writer, browse_prompt)?;
    output_writer
        .flush()
        .map_err(|error| DolrusError::new(format!("app-desktop could not flush the browse/open prompt: {error}")))?;

    let selected_rom_file_paths = match resolve_gba_browse_selection_input(working_directory, browse_catalog, &browse_selection_reader()?, rom_file_picker)? {
        Some(selected_rom_file_paths) => selected_rom_file_paths,
        None => return write_output(output_writer, "\nNo GBA launch requested."),
    };

    let launch_plan = build_gba_open_launch_plan(working_directory, &selected_rom_file_paths, None)?;
    let formatted_launch_output = execute_gba_launch_plan_and_format_output(working_directory, &launch_plan, headless_bridge_executor, html_viewer_opener)?;

    write_output(output_writer, &format!("\n{formatted_launch_output}"))
}

fn resolve_gba_browse_selection_input<RomFilePicker>(
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    browse_selection_input: &str,
    rom_file_picker: RomFilePicker,
) -> Result<Option<Vec<PathBuf>>, DolrusError>
where
    RomFilePicker: FnOnce(&Path) -> Result<Option<PathBuf>, DolrusError>,
{
    let trimmed_selection_input = browse_selection_input.trim();
    if trimmed_selection_input.is_empty()
        || trimmed_selection_input.eq_ignore_ascii_case("q")
        || trimmed_selection_input.eq_ignore_ascii_case("quit")
        || trimmed_selection_input.eq_ignore_ascii_case("exit")
    {
        return Ok(None);
    }

    if NATIVE_ROM_FILE_PICKER_SELECTION_COMMANDS
        .iter()
        .any(|selection_command| trimmed_selection_input.eq_ignore_ascii_case(selection_command))
    {
        return rom_file_picker(working_directory).map(|selected_rom_file_path| selected_rom_file_path.map(|rom_file_path| vec![rom_file_path]));
    }

    let lowered_selection_input = trimmed_selection_input.to_ascii_lowercase();
    let selection_tokens = if DIRECT_ROM_FILE_SELECTION_PREFIXES
        .iter()
        .any(|selection_prefix| lowered_selection_input.starts_with(selection_prefix))
    {
        vec![trimmed_selection_input]
    } else if trimmed_selection_input.contains(',') {
        trimmed_selection_input
            .split(',')
            .map(str::trim)
            .filter(|selection_token| !selection_token.is_empty())
            .collect::<Vec<_>>()
    } else {
        trimmed_selection_input
            .split_ascii_whitespace()
            .filter(|selection_token| !selection_token.is_empty())
            .collect::<Vec<_>>()
    };

    if selection_tokens.is_empty() {
        return Ok(None);
    }

    selection_tokens
        .into_iter()
        .map(|selection_token| parse_gba_browse_selection_token(working_directory, browse_catalog, selection_token))
        .collect::<Result<Vec<_>, DolrusError>>()
        .map(Some)
}

fn parse_gba_browse_selection_token(
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selection_token: &str,
) -> Result<PathBuf, DolrusError> {
    if let Some(direct_rom_file_path) = try_parse_direct_rom_file_selection(working_directory, selection_token)? {
        return Ok(direct_rom_file_path);
    }

    let selection_index = selection_token.parse::<usize>().map_err(|_| {
        DolrusError::new(format!(
            "app-desktop expected GBA ROM indexes, 'pick', file=PATH, path=PATH, or 'q' at the no-argument browse/open prompt, but received '{selection_token}'"
        ))
    })?;

    browse_catalog
        .rom_entries()
        .get(selection_index)
        .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
        .ok_or_else(|| {
            DolrusError::new(format!(
                "app-desktop could not open GBA ROM index {selection_index} from the no-argument browse/open prompt because the browse catalog only has {} entries",
                browse_catalog.rom_entries().len()
            ))
        })
}

fn try_parse_direct_rom_file_selection(
    working_directory: &Path,
    selection_token: &str,
) -> Result<Option<PathBuf>, DolrusError> {
    let lowered_selection_token = selection_token.to_ascii_lowercase();

    for selection_prefix in DIRECT_ROM_FILE_SELECTION_PREFIXES {
        if lowered_selection_token.starts_with(selection_prefix) {
            let rom_file_path = selection_token[selection_prefix.len()..].trim();
            if rom_file_path.is_empty() {
                return Err(DolrusError::new(
                    "app-desktop expected a non-empty GBA ROM file path after file= or path= at the no-argument browse/open prompt",
                ));
            }

            return resolve_direct_gba_rom_file_path(working_directory, Path::new(rom_file_path), " from the no-argument browse/open prompt").map(Some);
        }
    }

    Ok(None)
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::run_interactive_gba_browse_open_session;
    use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaLaunchPlan};

    #[test]
    fn interactive_browse_open_session_cancels_cleanly_when_the_user_quits() {
        let browse_catalog = build_test_browse_catalog();
        let mut output_buffer = Vec::new();

        run_interactive_gba_browse_open_session(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &mut output_buffer,
            &browse_catalog,
            || Ok("q".to_owned()),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
        )
        .unwrap();

        let formatted_output = String::from_utf8(output_buffer).unwrap();
        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("type 'pick' to choose a ROM file"));
        assert!(formatted_output.ends_with("\nNo GBA launch requested."));
    }

    #[test]
    fn interactive_browse_open_session_launches_selected_indexes_through_the_existing_headless_bridge() {
        let browse_catalog = build_test_browse_catalog();
        let mut output_buffer = Vec::new();

        run_interactive_gba_browse_open_session(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &mut output_buffer,
            &browse_catalog,
            || Ok("0, 1".to_owned()),
            |_working_directory| Ok(None),
            |working_directory, launch_plan: &AppDesktopGbaLaunchPlan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(launch_plan.console_launch_plans().len(), 2);
                assert_eq!(
                    launch_plan.console_launch_plans()[0].cartridge_rom_file_path(),
                    Path::new("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba")
                );
                assert_eq!(
                    launch_plan.console_launch_plans()[1].cartridge_rom_file_path(),
                    Path::new("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba")
                );
                Ok("Published frames: 2.".to_owned())
            },
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
        )
        .unwrap();

        let formatted_output = String::from_utf8(output_buffer).unwrap();
        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("\nDolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nlaunch-console console=0"));
        assert!(formatted_output.contains("\nlaunch-console console=1"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 2."));
    }

    #[test]
    fn interactive_browse_open_session_accepts_direct_rom_file_selections() {
        let temporary_repository_root = create_temporary_repository_layout("browse-direct-path");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let direct_rom_directory = temporary_repository_root.join("external-roms");
        let direct_rom_file_path = direct_rom_directory.join("Golden Sun.gba");

        std::fs::create_dir_all(&direct_rom_directory).unwrap();
        std::fs::write(&direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let browse_catalog = build_test_browse_catalog();
        let mut output_buffer = Vec::new();

        run_interactive_gba_browse_open_session(
            &nested_working_directory,
            &mut output_buffer,
            &browse_catalog,
            || Ok(format!("file={}", direct_rom_file_path.display())),
            |_working_directory| Ok(None),
            |working_directory, launch_plan: &AppDesktopGbaLaunchPlan| {
                assert_eq!(working_directory, nested_working_directory.as_path());
                assert_eq!(launch_plan.console_launch_plans().len(), 1);
                assert_eq!(launch_plan.console_launch_plans()[0].cartridge_rom_file_path(), direct_rom_file_path.as_path());
                assert_eq!(
                    launch_plan.console_launch_plans()[0].cartridge_save_output_file_path(),
                    direct_rom_directory.join("Golden Sun.sav").as_path()
                );
                Ok("Published frames: 1.".to_owned())
            },
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
        )
        .unwrap();

        let formatted_output = String::from_utf8(output_buffer).unwrap();
        assert!(formatted_output.contains("\nDolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 1."));

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn interactive_browse_open_session_accepts_native_picker_selections() {
        let temporary_repository_root = create_temporary_repository_layout("browse-picker-path");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let direct_rom_directory = temporary_repository_root.join("external-roms");
        let direct_rom_file_path = direct_rom_directory.join("Golden Sun.gba");

        std::fs::create_dir_all(&direct_rom_directory).unwrap();
        std::fs::write(&direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let browse_catalog = build_test_browse_catalog();
        let mut output_buffer = Vec::new();

        run_interactive_gba_browse_open_session(
            &nested_working_directory,
            &mut output_buffer,
            &browse_catalog,
            || Ok("pick".to_owned()),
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
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
        )
        .unwrap();

        let formatted_output = String::from_utf8(output_buffer).unwrap();
        assert!(formatted_output.contains("\nDolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 1."));

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn interactive_browse_open_session_cancels_cleanly_when_the_native_picker_returns_none() {
        let browse_catalog = build_test_browse_catalog();
        let mut output_buffer = Vec::new();

        run_interactive_gba_browse_open_session(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &mut output_buffer,
            &browse_catalog,
            || Ok("pick".to_owned()),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
        )
        .unwrap();

        let formatted_output = String::from_utf8(output_buffer).unwrap();
        assert!(formatted_output.ends_with("\nNo GBA launch requested."));
    }

    #[test]
    fn interactive_browse_open_session_reports_out_of_range_indexes() {
        let browse_catalog = build_test_browse_catalog();
        let mut output_buffer = Vec::new();

        let error = run_interactive_gba_browse_open_session(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &mut output_buffer,
            &browse_catalog,
            || Ok("9".to_owned()),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop could not open GBA ROM index 9 from the no-argument browse/open prompt because the browse catalog only has 2 entries"
        );
    }

    #[test]
    fn interactive_browse_open_session_reports_missing_direct_rom_files() {
        let temporary_repository_root = create_temporary_repository_layout("browse-missing-direct-path");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let browse_catalog = build_test_browse_catalog();
        let mut output_buffer = Vec::new();

        let error = run_interactive_gba_browse_open_session(
            &nested_working_directory,
            &mut output_buffer,
            &browse_catalog,
            || Ok("file=missing.gba".to_owned()),
            |_working_directory| Ok(None),
            |_working_directory, _launch_plan| Ok(String::new()),
            |_working_directory, _html_viewer_file_path| Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html")),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "app-desktop could not open the direct GBA ROM file '{}' from the no-argument browse/open prompt because it does not exist",
                nested_working_directory.join("missing.gba").display()
            )
        );

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn build_test_browse_catalog() -> AppDesktopGbaBrowseCatalog {
        AppDesktopGbaBrowseCatalog {
            rom_entries: vec![
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                    cartridge_save_file_exists: false,
                },
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Metroid Fusion.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav"),
                    cartridge_save_file_exists: true,
                },
            ],
        }
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-browse-open-{test_name}-{}-{unique_suffix}", std::process::id()));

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
