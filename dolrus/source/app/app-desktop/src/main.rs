use std::path::{Path, PathBuf};

use app_desktop::{
    AppDesktopCommand, build_gba_game_library_open_launch_plan, format_app_desktop_help_text, format_gba_browse_catalog, format_gba_launch_plan,
    load_gba_game_library_browse_catalog,
};
use app_gba_game_library::resolve_game_library_gba_rom_query;
use common_errors::DolrusError;

fn main() {
    match run_app_desktop() {
        Ok(formatted_output) => println!("{formatted_output}"),
        Err(error) => {
            eprintln!("Dolrus desktop run failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_app_desktop() -> Result<String, DolrusError> {
    run_app_desktop_with_arguments(&std::env::args().skip(1).collect::<Vec<_>>())
}

fn run_app_desktop_with_arguments(arguments: &[String]) -> Result<String, DolrusError> {
    let working_directory =
        std::env::current_dir().map_err(|error| DolrusError::new(format!("app-desktop could not determine the current working directory: {error}")))?;

    run_app_desktop_with_arguments_and_working_directory(arguments, &working_directory)
}

fn run_app_desktop_with_arguments_and_working_directory(
    arguments: &[String],
    working_directory: &Path,
) -> Result<String, DolrusError> {
    match AppDesktopCommand::parse_with_working_directory(arguments, working_directory)? {
        AppDesktopCommand::HelpRequested => Ok(format_app_desktop_help_text()),
        AppDesktopCommand::BrowseGbaGameLibrary => {
            let browse_catalog = load_gba_game_library_browse_catalog(working_directory)?;
            Ok(format_gba_browse_catalog(&browse_catalog))
        }
        AppDesktopCommand::OpenGbaGameLibraryRoms {
            rom_queries,
            html_viewer_output_file_path,
        } => {
            let selected_rom_file_paths = rom_queries
                .iter()
                .enumerate()
                .map(|(console_index, rom_query)| {
                    Ok(PathBuf::from(resolve_game_library_gba_rom_query(
                        working_directory,
                        console_index,
                        rom_query,
                        "--open-game-library-gba-rom",
                    )?))
                })
                .collect::<Result<Vec<_>, DolrusError>>()?;
            let launch_plan = build_gba_game_library_open_launch_plan(working_directory, &selected_rom_file_paths, html_viewer_output_file_path.as_deref())?;

            Ok(format_gba_launch_plan(&launch_plan))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::run_app_desktop_with_arguments_and_working_directory;

    #[test]
    fn run_app_desktop_with_no_arguments_formats_the_repo_gba_browse_catalog() {
        let temporary_repository_root = create_temporary_repository_layout("browse-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let formatted_output = run_app_desktop_with_arguments_and_working_directory(&[], &nested_working_directory).unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA browse catalog."));
        assert!(formatted_output.contains("\ngba-rom-entry index=0 file=Golden Sun.gba save=missing"));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn run_app_desktop_with_open_queries_formats_a_headless_bridge_launch_plan() {
        let temporary_repository_root = create_temporary_repository_layout("open-main");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let formatted_output = run_app_desktop_with_arguments_and_working_directory(
            &[
                "--open-game-library-gba-rom".to_owned(),
                "Golden".to_owned(),
                "--open-game-library-gba-rom".to_owned(),
                "Metroid".to_owned(),
            ],
            &nested_working_directory,
        )
        .unwrap();

        assert!(formatted_output.contains("Dolrus desktop GBA open plan."));
        assert!(formatted_output.contains("\nlaunch-console console=0"));
        assert!(formatted_output.contains("\nlaunch-console console=1"));
        assert!(formatted_output.contains("\nheadless-launch app-headless gba-linked-run --gba-count 2"));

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
