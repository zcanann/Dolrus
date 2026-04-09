use std::path::PathBuf;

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
    ViewGbaBitmapCapture {
        bitmap_file_path: PathBuf,
    },
    OpenGbaRoms {
        open_targets: Vec<AppDesktopGbaOpenTarget>,
        bitmap_output_file_path: Option<PathBuf>,
    },
}

impl AppDesktopCommand {
    pub fn parse(arguments: &[String]) -> Result<Self, DolrusError> {
        if arguments.is_empty() {
            return Ok(Self::BrowseGbaGameLibrary);
        }

        if arguments[0] == "--view-gba-bitmap-file" {
            let bitmap_file_path = arguments
                .get(1)
                .ok_or_else(|| DolrusError::new("app-desktop expected a bitmap capture file after --view-gba-bitmap-file"))?;
            if bitmap_file_path.is_empty() {
                return Err(DolrusError::new(
                    "app-desktop expected a non-empty bitmap capture file after --view-gba-bitmap-file",
                ));
            }
            if arguments.len() > 2 {
                return Err(DolrusError::new("app-desktop expected only --view-gba-bitmap-file PATH for native viewer mode"));
            }

            return Ok(Self::ViewGbaBitmapCapture {
                bitmap_file_path: PathBuf::from(bitmap_file_path),
            });
        }

        let mut open_targets = Vec::new();
        let mut bitmap_output_file_path = None;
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
                "--render-bitmap-file" => {
                    let value_index = argument_index + 1;
                    let output_file_path = arguments
                        .get(value_index)
                        .ok_or_else(|| DolrusError::new("app-desktop expected a bitmap output file after --render-bitmap-file"))?;
                    if output_file_path.is_empty() {
                        return Err(DolrusError::new(
                            "app-desktop expected a non-empty bitmap output file after --render-bitmap-file",
                        ));
                    }

                    bitmap_output_file_path = Some(PathBuf::from(output_file_path));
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
            if bitmap_output_file_path.is_some() {
                return Err(DolrusError::new(
                    "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before --render-bitmap-file",
                ));
            }

            return Ok(Self::BrowseGbaGameLibrary);
        }

        Ok(Self::OpenGbaRoms {
            open_targets,
            bitmap_output_file_path,
        })
    }
}

pub fn format_app_desktop_help_text() -> String {
    let mut help_text = String::new();
    help_text.push_str("Dolrus desktop browse/open launcher\n\n");
    help_text.push_str("Usage:\n");
    help_text.push_str("  app-desktop\n");
    help_text.push_str("  app-desktop [--open-game-library-gba-rom QUERY] [--open-gba-rom-file PATH] [--render-bitmap-file PATH]\n\n");
    help_text.push_str("Behavior:\n");
    help_text.push_str(
        "  No arguments first opens a native multi-file GBA picker rooted at the repo game library when available, then falls back to the terminal browse catalog for browse indexes, a native 'pick' file-dialog action, or file=PATH entries when the picker is canceled in a terminal session. Outside a terminal, picker cancelation falls back to the same stdout browse guidance instead of generating extra browser-facing HTML surfaces.\n",
    );
    help_text.push_str(
        "  One or more --open-game-library-gba-rom or --open-gba-rom-file values executes an N-console launch through the current browser-free bitmap capture path, then spawns the native desktop bitmap viewer against that capture.\n",
    );
    help_text.push_str("  --render-bitmap-file overrides the default bitmap capture output path for that launch plan.\n");
    help_text.push_str("  When browse/open setup fails, app-desktop reports the failure and follow-up commands through stdout/stderr.\n");
    help_text
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{AppDesktopCommand, AppDesktopGbaOpenTarget};

    #[test]
    fn parse_defaults_to_browse_when_no_arguments_are_provided() {
        let command = AppDesktopCommand::parse(&[]).unwrap();

        assert_eq!(command, AppDesktopCommand::BrowseGbaGameLibrary);
    }

    #[test]
    fn parse_collects_multiple_open_queries_and_a_bitmap_output_override() {
        let command = AppDesktopCommand::parse(&[
            "--open-game-library-gba-rom".to_owned(),
            "Golden Sun".to_owned(),
            "--open-gba-rom-file".to_owned(),
            "C:\\roms\\Metroid Fusion.gba".to_owned(),
            "--render-bitmap-file".to_owned(),
            "..\\captures\\desktop-viewer.bmp".to_owned(),
        ])
        .unwrap();

        assert_eq!(
            command,
            AppDesktopCommand::OpenGbaRoms {
                open_targets: vec![
                    AppDesktopGbaOpenTarget::GameLibraryQuery("Golden Sun".to_owned()),
                    AppDesktopGbaOpenTarget::RomFilePath(PathBuf::from("C:\\roms\\Metroid Fusion.gba")),
                ],
                bitmap_output_file_path: Some(PathBuf::from("..\\captures\\desktop-viewer.bmp")),
            }
        );
    }

    #[test]
    fn parse_supports_internal_bitmap_viewer_mode() {
        let command = AppDesktopCommand::parse(&[
            "--view-gba-bitmap-file".to_owned(),
            "..\\captures\\desktop-viewer.bmp".to_owned(),
        ])
        .unwrap();

        assert_eq!(
            command,
            AppDesktopCommand::ViewGbaBitmapCapture {
                bitmap_file_path: PathBuf::from("..\\captures\\desktop-viewer.bmp"),
            }
        );
    }

    #[test]
    fn parse_rejects_bitmap_output_override_without_an_open_query() {
        let error = AppDesktopCommand::parse(&[
            "--render-bitmap-file".to_owned(),
            "..\\captures\\desktop-viewer.bmp".to_owned(),
        ])
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before --render-bitmap-file"
        );
    }

    #[test]
    fn parse_rejects_missing_direct_rom_file_paths() {
        let error = AppDesktopCommand::parse(&["--open-gba-rom-file".to_owned()]).unwrap_err();

        assert_eq!(error.message(), "app-desktop expected a ROM file path after --open-gba-rom-file");
    }

    #[test]
    fn parse_rejects_unknown_options() {
        let error = AppDesktopCommand::parse(&["--unknown-option".to_owned()]).unwrap_err();

        assert_eq!(error.message(), "app-desktop does not recognize option '--unknown-option'");
    }

    #[test]
    fn parse_rejects_extra_arguments_in_internal_bitmap_viewer_mode() {
        let error = AppDesktopCommand::parse(&[
            "--view-gba-bitmap-file".to_owned(),
            "..\\captures\\desktop-viewer.bmp".to_owned(),
            "--open-gba-rom-file".to_owned(),
        ])
        .unwrap_err();

        assert_eq!(error.message(), "app-desktop expected only --view-gba-bitmap-file PATH for native viewer mode");
    }
}
