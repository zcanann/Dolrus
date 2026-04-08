use std::path::{Path, PathBuf};

use common_errors::DolrusError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppDesktopGbaOpenTarget {
    GameLibraryQuery(String),
    RomFilePath(PathBuf),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppDesktopCommand {
    HelpRequested,
    BrowseGbaGameLibrary,
    OpenGbaRoms {
        open_targets: Vec<AppDesktopGbaOpenTarget>,
        html_viewer_output_file_path: Option<PathBuf>,
    },
}

impl AppDesktopCommand {
    pub fn parse(arguments: &[String]) -> Result<Self, DolrusError> {
        let working_directory =
            std::env::current_dir().map_err(|error| DolrusError::new(format!("app-desktop could not determine the current working directory: {error}")))?;

        Self::parse_with_working_directory(arguments, &working_directory)
    }

    pub fn parse_with_working_directory(
        arguments: &[String],
        _working_directory: &Path,
    ) -> Result<Self, DolrusError> {
        if arguments.is_empty() {
            return Ok(Self::BrowseGbaGameLibrary);
        }

        let mut open_targets = Vec::new();
        let mut html_viewer_output_file_path = None;
        let mut argument_index = 0;
        while argument_index < arguments.len() {
            match arguments[argument_index].as_str() {
                "-h" | "--help" | "help" => return Ok(Self::HelpRequested),
                "--open-game-library-gba-rom" => {
                    let value_index = argument_index + 1;
                    let rom_query = arguments
                        .get(value_index)
                        .ok_or_else(|| DolrusError::new("app-desktop expected a ROM query after --open-game-library-gba-rom"))?;
                    if rom_query.is_empty() {
                        return Err(DolrusError::new("app-desktop expected a non-empty ROM query after --open-game-library-gba-rom"));
                    }

                    open_targets.push(AppDesktopGbaOpenTarget::GameLibraryQuery(rom_query.to_owned()));
                    argument_index = value_index + 1;
                }
                "--open-gba-rom-file" => {
                    let value_index = argument_index + 1;
                    let rom_file_path = arguments
                        .get(value_index)
                        .ok_or_else(|| DolrusError::new("app-desktop expected a ROM file path after --open-gba-rom-file"))?;
                    if rom_file_path.is_empty() {
                        return Err(DolrusError::new("app-desktop expected a non-empty ROM file path after --open-gba-rom-file"));
                    }

                    open_targets.push(AppDesktopGbaOpenTarget::RomFilePath(PathBuf::from(rom_file_path)));
                    argument_index = value_index + 1;
                }
                "--render-html-file" => {
                    let value_index = argument_index + 1;
                    let output_file_path = arguments
                        .get(value_index)
                        .ok_or_else(|| DolrusError::new("app-desktop expected an HTML viewer output file after --render-html-file"))?;
                    if output_file_path.is_empty() {
                        return Err(DolrusError::new(
                            "app-desktop expected a non-empty HTML viewer output file after --render-html-file",
                        ));
                    }

                    html_viewer_output_file_path = Some(PathBuf::from(output_file_path));
                    argument_index = value_index + 1;
                }
                unknown_option if unknown_option.starts_with('-') => {
                    return Err(DolrusError::new(format!("app-desktop does not recognize option '{unknown_option}'")));
                }
                unknown_argument => {
                    return Err(DolrusError::new(format!("app-desktop does not recognize argument '{unknown_argument}'")));
                }
            }
        }

        if open_targets.is_empty() {
            if html_viewer_output_file_path.is_some() {
                return Err(DolrusError::new(
                    "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before --render-html-file",
                ));
            }

            return Ok(Self::BrowseGbaGameLibrary);
        }

        Ok(Self::OpenGbaRoms {
            open_targets,
            html_viewer_output_file_path,
        })
    }
}

pub fn format_app_desktop_help_text() -> String {
    let mut help_text = String::new();
    help_text.push_str("Dolrus desktop browse/open launcher\n\n");
    help_text.push_str("Usage:\n");
    help_text.push_str("  app-desktop\n");
    help_text.push_str("  app-desktop [--open-game-library-gba-rom QUERY] [--open-gba-rom-file PATH] [--render-html-file PATH]\n\n");
    help_text.push_str("Behavior:\n");
    help_text.push_str(
        "  No arguments loads the repo GBA game-library catalog, prompts for browse indexes, a native 'pick' file-dialog action, or file=PATH entries, and opens them through the current HTML-backed GBA client path.\n",
    );
    help_text.push_str(
        "  One or more --open-game-library-gba-rom or --open-gba-rom-file values executes an N-console launch through the current HTML-backed GBA client path.\n",
    );
    help_text.push_str("  --render-html-file overrides the default capture output path for that launch plan.\n");
    help_text
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{AppDesktopCommand, AppDesktopGbaOpenTarget};

    #[test]
    fn parse_defaults_to_browse_when_no_arguments_are_provided() {
        let command = AppDesktopCommand::parse_with_working_directory(&[], Path::new("C:/Projects/Dolrus/dolrus")).unwrap();

        assert_eq!(command, AppDesktopCommand::BrowseGbaGameLibrary);
    }

    #[test]
    fn parse_collects_multiple_open_queries_and_an_html_output_override() {
        let command = AppDesktopCommand::parse_with_working_directory(
            &[
                "--open-game-library-gba-rom".to_owned(),
                "Golden Sun".to_owned(),
                "--open-gba-rom-file".to_owned(),
                "C:\\roms\\Metroid Fusion.gba".to_owned(),
                "--render-html-file".to_owned(),
                "..\\captures\\desktop-viewer.html".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap();

        assert_eq!(
            command,
            AppDesktopCommand::OpenGbaRoms {
                open_targets: vec![
                    AppDesktopGbaOpenTarget::GameLibraryQuery("Golden Sun".to_owned()),
                    AppDesktopGbaOpenTarget::RomFilePath(PathBuf::from("C:\\roms\\Metroid Fusion.gba")),
                ],
                html_viewer_output_file_path: Some(PathBuf::from("..\\captures\\desktop-viewer.html")),
            }
        );
    }

    #[test]
    fn parse_rejects_html_output_override_without_an_open_query() {
        let error = AppDesktopCommand::parse_with_working_directory(
            &[
                "--render-html-file".to_owned(),
                "..\\captures\\desktop-viewer.html".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before --render-html-file"
        );
    }

    #[test]
    fn parse_rejects_missing_direct_rom_file_paths() {
        let error = AppDesktopCommand::parse_with_working_directory(&["--open-gba-rom-file".to_owned()], Path::new("C:/Projects/Dolrus/dolrus")).unwrap_err();

        assert_eq!(error.message(), "app-desktop expected a ROM file path after --open-gba-rom-file");
    }

    #[test]
    fn parse_rejects_unknown_options() {
        let error = AppDesktopCommand::parse_with_working_directory(&["--unknown-option".to_owned()], Path::new("C:/Projects/Dolrus/dolrus")).unwrap_err();

        assert_eq!(error.message(), "app-desktop does not recognize option '--unknown-option'");
    }
}
