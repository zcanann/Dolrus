use std::path::{Path, PathBuf};

#[cfg(feature = "gc-wii")]
use app_gc_wii_game_library::resolve_game_library_gc_wii_disc_query;
use common_errors::DolrusError;

#[cfg(feature = "gc-wii")]
use crate::AppDesktopGcWiiDiscDiagnosticsOptions;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppDesktopGbaOpenTarget {
    GameLibraryQuery(String),
    RomFilePath(PathBuf),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppDesktopCommand {
    HelpRequested,
    OpenMainWindow,
    ViewGbaBitmapCapture {
        bitmap_file_path: PathBuf,
    },
    #[cfg(feature = "gc-wii")]
    RunGcWiiDiscDiagnostics {
        diagnostics_options: AppDesktopGcWiiDiscDiagnosticsOptions,
    },
    OpenGbaRoms {
        open_targets: Vec<AppDesktopGbaOpenTarget>,
        html_viewer_output_file_path: Option<PathBuf>,
        bitmap_output_file_path: Option<PathBuf>,
    },
}

impl AppDesktopCommand {
    pub fn parse(
        arguments: &[String],
        #[cfg(feature = "gc-wii")] working_directory: &Path,
        #[cfg(not(feature = "gc-wii"))] _working_directory: &Path,
    ) -> Result<Self, DolrusError> {
        if arguments.is_empty() {
            return Ok(Self::OpenMainWindow);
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

        #[cfg(feature = "gc-wii")]
        if arguments[0] == "gc-wii-disc-diagnostics" {
            return Ok(Self::RunGcWiiDiscDiagnostics {
                diagnostics_options: parse_gc_wii_disc_diagnostics_arguments(&arguments[1..], working_directory)?,
            });
        }

        let mut open_targets = Vec::new();
        let mut html_viewer_output_file_path = None;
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
            if html_viewer_output_file_path.is_some() || bitmap_output_file_path.is_some() {
                return Err(DolrusError::new(
                    "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before a render output override",
                ));
            }

            return Ok(Self::OpenMainWindow);
        }

        Ok(Self::OpenGbaRoms {
            open_targets,
            html_viewer_output_file_path,
            bitmap_output_file_path,
        })
    }
}

pub fn format_app_desktop_help_text() -> String {
    let mut help_text = String::new();
    help_text.push_str("Dolrus desktop launcher\n\n");
    help_text.push_str("Usage:\n");
    help_text.push_str("  app-desktop\n");
    help_text
        .push_str("  app-desktop [--open-game-library-gba-rom QUERY] [--open-gba-rom-file PATH] [--render-html-file PATH] [--render-bitmap-file PATH]\n\n");
    #[cfg(feature = "gc-wii")]
    help_text.push_str("  app-desktop gc-wii-disc-diagnostics (--disc-file PATH | --game-library-gc-wii-disc QUERY) [--diagnostics-directory PATH] [--gamecube-ipl-file PATH] [--wii-common-key INDEX=HEXKEY] [--max-apploader-callback-instructions N] [--main-dol-instructions N] [--main-dol-trace-instructions N] [--main-dol-read-capture-limit N] [--main-dol-write-capture-limit N] [--main-dol-capture-address-start ADDRESS] [--main-dol-capture-address-end ADDRESS]\n\n");
    #[cfg(not(feature = "gc-wii"))]
    help_text.push('\n');
    help_text.push_str("Behavior:\n");
    help_text.push_str(
        "  No arguments opens the native Dolrus desktop main window, which lists repo GBA ROMs in-window, supports multi-selection, allows direct ROM file picking, and renders the latest capture in that same docked workspace.\n",
    );
    help_text.push_str(
        "  One or more --open-game-library-gba-rom or --open-gba-rom-file values executes an N-console launch through app-headless, waits for the first visible frame publication by default, writes an HTML viewer by default, and opens that viewer in the system browser.\n",
    );
    #[cfg(feature = "gc-wii")]
    help_text.push_str(
        "  gc-wii-disc-diagnostics runs the GC/Wii diagnostics bundle through app-headless, defaults the output bundle into the repo captures directory when possible, and reports the resulting manifest/artifact paths through one desktop-facing summary.\n",
    );
    help_text.push_str("  --render-html-file overrides the default HTML viewer output path for that launch plan.\n");
    help_text.push_str("  --render-bitmap-file publishes a bitmap capture for that launch plan.\n");
    help_text.push_str("  Passing both output flags publishes both artifacts from the same launch.\n");
    help_text.push_str("  When browse/open setup fails, app-desktop reports the failure and follow-up commands through stdout/stderr.\n");
    help_text
}

#[cfg(feature = "gc-wii")]
fn parse_gc_wii_disc_diagnostics_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<AppDesktopGcWiiDiscDiagnosticsOptions, DolrusError> {
    let mut disc_file_path = None;
    let mut game_library_gc_wii_disc_query = None;
    let mut diagnostics_directory_path = None;
    let mut gamecube_ipl_file_path = None;
    let mut maximum_apploader_callback_instruction_count = None;
    let mut main_dol_instruction_count = None;
    let mut main_dol_trace_instruction_count = None;
    let mut main_dol_read_capture_limit = None;
    let mut main_dol_write_capture_limit = None;
    let mut main_dol_capture_address_start = None;
    let mut main_dol_capture_address_end_exclusive = None;
    let mut wii_common_keys = Vec::new();

    let mut argument_index = 0;
    while argument_index < arguments.len() {
        match arguments[argument_index].as_str() {
            "--disc-file" => {
                let value_index = argument_index + 1;
                disc_file_path = Some(parse_path_argument(arguments, value_index, "GC/Wii disc file", "--disc-file")?);
                argument_index = value_index + 1;
            }
            "--game-library-gc-wii-disc" => {
                let value_index = argument_index + 1;
                let disc_query = arguments
                    .get(value_index)
                    .ok_or_else(|| DolrusError::new("app-desktop expected a repo game-library GC/Wii disc query after --game-library-gc-wii-disc"))?;
                if disc_query.is_empty() {
                    return Err(DolrusError::new(
                        "app-desktop expected a non-empty repo game-library GC/Wii disc query after --game-library-gc-wii-disc",
                    ));
                }

                game_library_gc_wii_disc_query = Some(disc_query.to_owned());
                argument_index = value_index + 1;
            }
            "--diagnostics-directory" => {
                let value_index = argument_index + 1;
                diagnostics_directory_path = Some(parse_path_argument(
                    arguments,
                    value_index,
                    "GC/Wii diagnostics directory",
                    "--diagnostics-directory",
                )?);
                argument_index = value_index + 1;
            }
            "--gamecube-ipl-file" => {
                let value_index = argument_index + 1;
                gamecube_ipl_file_path = Some(parse_path_argument(arguments, value_index, "GameCube IPL file", "--gamecube-ipl-file")?);
                argument_index = value_index + 1;
            }
            "--max-apploader-callback-instructions" => {
                let value_index = argument_index + 1;
                maximum_apploader_callback_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "maximum apploader callback instruction count",
                    "--max-apploader-callback-instructions",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-instructions" => {
                let value_index = argument_index + 1;
                main_dol_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL instruction count",
                    "--main-dol-instructions",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-trace-instructions" => {
                let value_index = argument_index + 1;
                main_dol_trace_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL trace instruction count",
                    "--main-dol-trace-instructions",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-read-capture-limit" => {
                let value_index = argument_index + 1;
                main_dol_read_capture_limit = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL read capture limit",
                    "--main-dol-read-capture-limit",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-write-capture-limit" => {
                let value_index = argument_index + 1;
                main_dol_write_capture_limit = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL write capture limit",
                    "--main-dol-write-capture-limit",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-capture-address-start" => {
                let value_index = argument_index + 1;
                main_dol_capture_address_start = Some(parse_u32_argument(
                    arguments,
                    value_index,
                    "main-DOL capture address start",
                    "--main-dol-capture-address-start",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-capture-address-end" => {
                let value_index = argument_index + 1;
                main_dol_capture_address_end_exclusive = Some(parse_u32_argument(
                    arguments,
                    value_index,
                    "main-DOL capture address end",
                    "--main-dol-capture-address-end",
                )?);
                argument_index = value_index + 1;
            }
            "--wii-common-key" => {
                let value_index = argument_index + 1;
                wii_common_keys.push(parse_wii_common_key(arguments, value_index)?);
                argument_index = value_index + 1;
            }
            unknown_option if unknown_option.starts_with('-') => {
                return Err(DolrusError::new(format!(
                    "app-desktop does not recognize GC/Wii diagnostics option '{unknown_option}'"
                )));
            }
            unknown_argument => {
                return Err(DolrusError::new(format!(
                    "app-desktop does not recognize GC/Wii diagnostics argument '{unknown_argument}'"
                )));
            }
        }
    }

    let (disc_file_path, game_library_gc_wii_disc_query) = match (disc_file_path, game_library_gc_wii_disc_query) {
        (Some(_), Some(_)) => {
            return Err(DolrusError::new(
                "app-desktop expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-diagnostics",
            ));
        }
        (Some(disc_file_path), None) => (disc_file_path, None),
        (None, Some(game_library_gc_wii_disc_query)) => (
            PathBuf::from(resolve_game_library_gc_wii_disc_query(
                working_directory,
                &game_library_gc_wii_disc_query,
                "--game-library-gc-wii-disc",
            )?),
            Some(game_library_gc_wii_disc_query),
        ),
        (None, None) => {
            return Err(DolrusError::new(
                "app-desktop expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-diagnostics",
            ));
        }
    };
    let mut diagnostics_options = AppDesktopGcWiiDiscDiagnosticsOptions::new(disc_file_path);
    if let Some(game_library_gc_wii_disc_query) = game_library_gc_wii_disc_query {
        diagnostics_options = diagnostics_options.with_game_library_gc_wii_disc_query(game_library_gc_wii_disc_query);
    }
    if let Some(diagnostics_directory_path) = diagnostics_directory_path {
        diagnostics_options = diagnostics_options.with_diagnostics_directory_path(diagnostics_directory_path);
    }
    if let Some(gamecube_ipl_file_path) = gamecube_ipl_file_path {
        diagnostics_options = diagnostics_options.with_gamecube_ipl_file_path(gamecube_ipl_file_path);
    }
    if let Some(maximum_apploader_callback_instruction_count) = maximum_apploader_callback_instruction_count {
        diagnostics_options = diagnostics_options.with_maximum_apploader_callback_instruction_count(maximum_apploader_callback_instruction_count);
    }
    if let Some(main_dol_instruction_count) = main_dol_instruction_count {
        diagnostics_options = diagnostics_options.with_main_dol_instruction_count(main_dol_instruction_count);
    }
    if let Some(main_dol_trace_instruction_count) = main_dol_trace_instruction_count {
        diagnostics_options = diagnostics_options.with_main_dol_trace_instruction_count(main_dol_trace_instruction_count);
    }
    if let Some(main_dol_read_capture_limit) = main_dol_read_capture_limit {
        diagnostics_options = diagnostics_options.with_main_dol_read_capture_limit(main_dol_read_capture_limit);
    }
    if let Some(main_dol_write_capture_limit) = main_dol_write_capture_limit {
        diagnostics_options = diagnostics_options.with_main_dol_write_capture_limit(main_dol_write_capture_limit);
    }

    match (main_dol_capture_address_start, main_dol_capture_address_end_exclusive) {
        (Some(start_address), Some(end_address_exclusive)) => {
            diagnostics_options = diagnostics_options.with_main_dol_capture_address_range(start_address, end_address_exclusive);
        }
        (None, None) => {}
        _ => {
            return Err(DolrusError::new(
                "app-desktop expected both --main-dol-capture-address-start and --main-dol-capture-address-end together for gc-wii-disc-diagnostics",
            ));
        }
    }

    for (common_key_index, common_key_bytes) in wii_common_keys {
        diagnostics_options = diagnostics_options.with_wii_common_key(common_key_index, common_key_bytes);
    }

    Ok(diagnostics_options)
}

#[cfg(feature = "gc-wii")]
fn parse_path_argument(
    arguments: &[String],
    value_index: usize,
    path_label: &str,
    option_name: &str,
) -> Result<PathBuf, DolrusError> {
    let path_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-desktop expected {path_label} after {option_name}")))?;
    if path_value.is_empty() {
        return Err(DolrusError::new(format!("app-desktop expected a non-empty {path_label} after {option_name}")));
    }

    Ok(PathBuf::from(path_value))
}

#[cfg(feature = "gc-wii")]
fn parse_u64_argument(
    arguments: &[String],
    value_index: usize,
    value_label: &str,
    option_name: &str,
) -> Result<u64, DolrusError> {
    let value_text = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-desktop expected {value_label} after {option_name}")))?;
    value_text.parse::<u64>().map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not parse the {value_label} '{value_text}' after {option_name}: {error}"
        ))
    })
}

#[cfg(feature = "gc-wii")]
fn parse_u32_argument(
    arguments: &[String],
    value_index: usize,
    value_label: &str,
    option_name: &str,
) -> Result<u32, DolrusError> {
    let value_text = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-desktop expected {value_label} after {option_name}")))?;
    parse_u32_value(value_text).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not parse the {value_label} '{value_text}' after {option_name}: {error}"
        ))
    })
}

#[cfg(feature = "gc-wii")]
fn parse_u32_value(value_text: &str) -> Result<u32, std::num::ParseIntError> {
    if let Some(hexadecimal_value_text) = value_text
        .strip_prefix("0x")
        .or_else(|| value_text.strip_prefix("0X"))
    {
        return u32::from_str_radix(hexadecimal_value_text, 16);
    }

    value_text.parse::<u32>()
}

#[cfg(feature = "gc-wii")]
fn parse_wii_common_key(
    arguments: &[String],
    value_index: usize,
) -> Result<(u8, [u8; 16]), DolrusError> {
    let encoded_common_key = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new("app-desktop expected INDEX=HEXKEY after --wii-common-key"))?;
    let (index_text, hex_key_text) = encoded_common_key.split_once('=').ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop expected INDEX=HEXKEY after --wii-common-key, but received '{encoded_common_key}'"
        ))
    })?;

    let common_key_index = index_text.parse::<u8>().map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not parse the Wii common key index '{index_text}' before --wii-common-key: {error}"
        ))
    })?;

    let common_key_hex = hex_key_text.trim();
    if common_key_hex.len() != 32 {
        return Err(DolrusError::new(format!(
            "app-desktop expected 32 hex characters after --wii-common-key, but received {} in '{common_key_hex}'",
            common_key_hex.len()
        )));
    }

    let mut common_key_bytes = [0u8; 16];
    for byte_index in 0..common_key_bytes.len() {
        let hex_byte_start = byte_index * 2;
        let hex_byte_end = hex_byte_start + 2;
        common_key_bytes[byte_index] = u8::from_str_radix(&common_key_hex[hex_byte_start..hex_byte_end], 16).map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not parse the Wii common key bytes '{common_key_hex}' after --wii-common-key: {error}"
            ))
        })?;
    }

    Ok((common_key_index, common_key_bytes))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{AppDesktopCommand, AppDesktopGbaOpenTarget};
    #[cfg(feature = "gc-wii")]
    use crate::AppDesktopGcWiiDiscDiagnosticsOptions;

    #[test]
    fn parse_defaults_to_main_window_when_no_arguments_are_provided() {
        let command = AppDesktopCommand::parse(&[], Path::new("C:/Projects/Dolrus/dolrus")).unwrap();

        assert_eq!(command, AppDesktopCommand::OpenMainWindow);
    }

    #[test]
    fn parse_collects_multiple_open_queries_and_an_html_output_override() {
        let command = AppDesktopCommand::parse(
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
                bitmap_output_file_path: None,
            }
        );
    }

    #[test]
    fn parse_supports_internal_bitmap_viewer_mode() {
        let command = AppDesktopCommand::parse(
            &[
                "--view-gba-bitmap-file".to_owned(),
                "..\\captures\\desktop-viewer.bmp".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap();

        assert_eq!(
            command,
            AppDesktopCommand::ViewGbaBitmapCapture {
                bitmap_file_path: PathBuf::from("..\\captures\\desktop-viewer.bmp"),
            }
        );
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn parse_supports_the_gc_wii_disc_diagnostics_subcommand() {
        let command = AppDesktopCommand::parse(
            &[
                "gc-wii-disc-diagnostics".to_owned(),
                "--disc-file".to_owned(),
                "C:\\roms\\Wind Waker.gcm".to_owned(),
                "--diagnostics-directory".to_owned(),
                "..\\captures\\gc-wii".to_owned(),
                "--main-dol-instructions".to_owned(),
                "18".to_owned(),
                "--wii-common-key".to_owned(),
                "1=42424242424242424242424242424242".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap();

        assert_eq!(
            command,
            AppDesktopCommand::RunGcWiiDiscDiagnostics {
                diagnostics_options: AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:\\roms\\Wind Waker.gcm"))
                    .with_diagnostics_directory_path(PathBuf::from("..\\captures\\gc-wii"))
                    .with_main_dol_instruction_count(18)
                    .with_wii_common_key(1, [0x42; 16]),
            }
        );
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn parse_supports_the_gc_wii_repo_disc_query_subcommand() {
        let temporary_repository_root = create_temporary_repository_layout("gc-wii-repo-disc-query");
        let working_directory = temporary_repository_root.join("dolrus");
        let repo_disc_file_path = temporary_repository_root
            .join("game_library")
            .join("Wind Waker.gcm");
        fs::write(&repo_disc_file_path, [0x22; 32]).unwrap();

        let command = AppDesktopCommand::parse(
            &[
                "gc-wii-disc-diagnostics".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Wind Waker.gcm".to_owned(),
                "--diagnostics-directory".to_owned(),
                "..\\captures\\gc-wii".to_owned(),
            ],
            &working_directory,
        )
        .unwrap();

        assert_eq!(
            command,
            AppDesktopCommand::RunGcWiiDiscDiagnostics {
                diagnostics_options: AppDesktopGcWiiDiscDiagnosticsOptions::new(repo_disc_file_path.clone())
                    .with_game_library_gc_wii_disc_query("Wind Waker.gcm")
                    .with_diagnostics_directory_path(PathBuf::from("..\\captures\\gc-wii")),
            }
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn parse_rejects_render_output_override_without_an_open_query() {
        let error = AppDesktopCommand::parse(
            &[
                "--render-html-file".to_owned(),
                "..\\captures\\desktop-viewer.html".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before a render output override"
        );
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn parse_rejects_half_of_a_gc_wii_capture_address_range() {
        let error = AppDesktopCommand::parse(
            &[
                "gc-wii-disc-diagnostics".to_owned(),
                "--disc-file".to_owned(),
                "C:\\roms\\Galaxy.iso".to_owned(),
                "--main-dol-capture-address-start".to_owned(),
                "0x80003200".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop expected both --main-dol-capture-address-start and --main-dol-capture-address-end together for gc-wii-disc-diagnostics"
        );
    }

    #[cfg(feature = "gc-wii")]
    #[test]
    fn parse_rejects_conflicting_gc_wii_disc_sources() {
        let error = AppDesktopCommand::parse(
            &[
                "gc-wii-disc-diagnostics".to_owned(),
                "--disc-file".to_owned(),
                "C:\\roms\\Galaxy.iso".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Wind Waker.gcm".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-diagnostics"
        );
    }

    #[test]
    fn parse_accepts_combined_render_output_overrides() {
        let command = AppDesktopCommand::parse(
            &[
                "--open-gba-rom-file".to_owned(),
                "C:\\roms\\Golden Sun.gba".to_owned(),
                "--render-html-file".to_owned(),
                "..\\captures\\desktop-viewer.html".to_owned(),
                "--render-bitmap-file".to_owned(),
                "..\\captures\\desktop-viewer.bmp".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap();

        assert_eq!(
            command,
            AppDesktopCommand::OpenGbaRoms {
                open_targets: vec![AppDesktopGbaOpenTarget::RomFilePath(PathBuf::from(
                    "C:\\roms\\Golden Sun.gba"
                ))],
                html_viewer_output_file_path: Some(PathBuf::from("..\\captures\\desktop-viewer.html")),
                bitmap_output_file_path: Some(PathBuf::from("..\\captures\\desktop-viewer.bmp")),
            }
        );
    }

    #[test]
    fn parse_rejects_missing_direct_rom_file_paths() {
        let error = AppDesktopCommand::parse(&["--open-gba-rom-file".to_owned()], Path::new("C:/Projects/Dolrus/dolrus")).unwrap_err();

        assert_eq!(error.message(), "app-desktop expected a ROM file path after --open-gba-rom-file");
    }

    #[test]
    fn parse_rejects_unknown_options() {
        let error = AppDesktopCommand::parse(&["--unknown-option".to_owned()], Path::new("C:/Projects/Dolrus/dolrus")).unwrap_err();

        assert_eq!(error.message(), "app-desktop does not recognize option '--unknown-option'");
    }

    #[test]
    fn parse_rejects_extra_arguments_in_internal_bitmap_viewer_mode() {
        let error = AppDesktopCommand::parse(
            &[
                "--view-gba-bitmap-file".to_owned(),
                "..\\captures\\desktop-viewer.bmp".to_owned(),
                "--open-gba-rom-file".to_owned(),
            ],
            Path::new("C:/Projects/Dolrus/dolrus"),
        )
        .unwrap_err();

        assert_eq!(error.message(), "app-desktop expected only --view-gba-bitmap-file PATH for native viewer mode");
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-command-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }
}
