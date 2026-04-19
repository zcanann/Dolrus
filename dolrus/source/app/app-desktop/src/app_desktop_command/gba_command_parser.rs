use std::path::PathBuf;

use common_errors::DolrusError;

use super::{AppDesktopCommand, AppDesktopGbaOpenTarget};

pub(super) fn parse_gba_command_arguments(arguments: &[String]) -> Result<AppDesktopCommand, DolrusError> {
    if arguments.is_empty() {
        return Ok(AppDesktopCommand::OpenMainWindow);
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

        return Ok(AppDesktopCommand::ViewGbaBitmapCapture {
            bitmap_file_path: PathBuf::from(bitmap_file_path),
        });
    }

    let mut open_targets = Vec::new();
    let mut use_repo_gba_bios = false;
    let mut html_viewer_output_file_path = None;
    let mut bitmap_output_file_path = None;
    let mut argument_index = 0;
    while argument_index < arguments.len() {
        match arguments[argument_index].as_str() {
            "-h" | "--help" | "help" => return Ok(AppDesktopCommand::HelpRequested),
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
            "--use-repo-gba-bios" => {
                use_repo_gba_bios = true;
                argument_index += 1;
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
        if use_repo_gba_bios || html_viewer_output_file_path.is_some() || bitmap_output_file_path.is_some() {
            return Err(DolrusError::new(
                "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before a launch override",
            ));
        }

        return Ok(AppDesktopCommand::OpenMainWindow);
    }

    Ok(AppDesktopCommand::OpenGbaRoms {
        open_targets,
        use_repo_gba_bios,
        html_viewer_output_file_path,
        bitmap_output_file_path,
    })
}
