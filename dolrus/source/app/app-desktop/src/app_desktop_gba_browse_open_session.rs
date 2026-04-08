use std::io::Write;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use crate::{
    AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, build_gba_game_library_open_launch_plan, format_gba_browse_catalog, format_gba_launch_execution,
};

pub fn run_interactive_gba_browse_open_session<OutputWriter, BrowseSelectionReader, HeadlessBridgeExecutor>(
    working_directory: &Path,
    output_writer: &mut OutputWriter,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    browse_selection_reader: BrowseSelectionReader,
    headless_bridge_executor: HeadlessBridgeExecutor,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
    BrowseSelectionReader: FnOnce() -> Result<String, DolrusError>,
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
{
    write_output(output_writer, &format_gba_browse_catalog(browse_catalog))?;

    if browse_catalog.rom_entries().is_empty() {
        return write_output(output_writer, "\nNo GBA launch is available because the repo GBA game library is empty.");
    }

    write_output(
        output_writer,
        "\nSelect one or more GBA ROM indexes to open, separated by commas, or 'q' to exit: ",
    )?;
    output_writer
        .flush()
        .map_err(|error| DolrusError::new(format!("app-desktop could not flush the browse/open prompt: {error}")))?;

    let selected_rom_file_paths = match parse_gba_browse_selection_input(browse_catalog, &browse_selection_reader()?)? {
        Some(selected_rom_file_paths) => selected_rom_file_paths,
        None => return write_output(output_writer, "\nNo GBA launch requested."),
    };

    let launch_plan = build_gba_game_library_open_launch_plan(working_directory, &selected_rom_file_paths, None)?;
    let headless_output = headless_bridge_executor(working_directory, &launch_plan)?;

    write_output(output_writer, &format!("\n{}", format_gba_launch_execution(&launch_plan, &headless_output)))
}

fn parse_gba_browse_selection_input(
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    browse_selection_input: &str,
) -> Result<Option<Vec<PathBuf>>, DolrusError> {
    let trimmed_selection_input = browse_selection_input.trim();
    if trimmed_selection_input.is_empty()
        || trimmed_selection_input.eq_ignore_ascii_case("q")
        || trimmed_selection_input.eq_ignore_ascii_case("quit")
        || trimmed_selection_input.eq_ignore_ascii_case("exit")
    {
        return Ok(None);
    }

    let selection_indexes = trimmed_selection_input
        .split(|character: char| character == ',' || character.is_ascii_whitespace())
        .filter(|selection_token| !selection_token.is_empty())
        .map(|selection_token| {
            selection_token.parse::<usize>().map_err(|_| {
                DolrusError::new(format!(
                    "app-desktop expected GBA ROM indexes or 'q' at the no-argument browse/open prompt, but received '{selection_token}'"
                ))
            })
        })
        .collect::<Result<Vec<_>, DolrusError>>()?;

    if selection_indexes.is_empty() {
        return Ok(None);
    }

    selection_indexes
        .into_iter()
        .map(|selection_index| {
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
        })
        .collect::<Result<Vec<_>, DolrusError>>()
        .map(Some)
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
    use std::path::{Path, PathBuf};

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
            |_working_directory, _launch_plan| Ok(String::new()),
        )
        .unwrap();

        let formatted_output = String::from_utf8(output_buffer).unwrap();
        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("Select one or more GBA ROM indexes to open"));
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
        )
        .unwrap();

        let formatted_output = String::from_utf8(output_buffer).unwrap();
        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("\nDolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nlaunch-console console=0"));
        assert!(formatted_output.contains("\nlaunch-console console=1"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 2."));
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
            |_working_directory, _launch_plan| Ok(String::new()),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop could not open GBA ROM index 9 from the no-argument browse/open prompt because the browse catalog only has 2 entries"
        );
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
}
