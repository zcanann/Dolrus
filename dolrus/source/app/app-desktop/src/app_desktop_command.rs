use std::path::{Path, PathBuf};

use common_errors::DolrusError;

mod gba_command_parser;
#[cfg(feature = "gc-wii")]
mod gc_wii_diagnostics_argument_parser;
#[cfg(test)]
mod tests;

use gba_command_parser::parse_gba_command_arguments;
#[cfg(feature = "gc-wii")]
use gc_wii_diagnostics_argument_parser::parse_gc_wii_disc_diagnostics_arguments;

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
        use_repo_gba_bios: bool,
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
        #[cfg(feature = "gc-wii")]
        if arguments
            .first()
            .is_some_and(|first_argument| first_argument == "gc-wii-disc-diagnostics")
        {
            return Ok(Self::RunGcWiiDiscDiagnostics {
                diagnostics_options: parse_gc_wii_disc_diagnostics_arguments(&arguments[1..], working_directory)?,
            });
        }

        parse_gba_command_arguments(arguments)
    }
}

pub fn format_app_desktop_help_text() -> String {
    let mut help_text = String::new();
    help_text.push_str("Dolrus desktop launcher\n\n");
    help_text.push_str("Usage:\n");
    help_text.push_str("  app-desktop\n");
    help_text
        .push_str("  app-desktop [--open-game-library-gba-rom QUERY] [--open-gba-rom-file PATH] [--use-repo-gba-bios] [--render-html-file PATH] [--render-bitmap-file PATH]\n\n");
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
    help_text.push_str(
        "  --use-repo-gba-bios opts that launch into the repo GBA BIOS when game_library/gba_bios.bin exists; otherwise app-desktop keeps the default skip-BIOS startup path.\n",
    );
    help_text.push_str("  --render-html-file overrides the default HTML viewer output path for that launch plan.\n");
    help_text.push_str("  --render-bitmap-file publishes a bitmap capture for that launch plan.\n");
    help_text.push_str("  Passing both output flags publishes both artifacts from the same launch.\n");
    help_text.push_str("  When browse/open setup fails, app-desktop reports the failure and follow-up commands through stdout/stderr.\n");
    help_text
}
