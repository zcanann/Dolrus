#[cfg(feature = "gc-wii")]
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(feature = "gc-wii")]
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
            use_repo_gba_bios: false,
            html_viewer_output_file_path: Some(PathBuf::from("..\\captures\\desktop-viewer.html")),
            bitmap_output_file_path: None,
        }
    );
}

#[test]
fn parse_accepts_an_explicit_repo_bios_opt_in_for_gba_launches() {
    let command = AppDesktopCommand::parse(
        &[
            "--open-game-library-gba-rom".to_owned(),
            "Golden Sun.gba".to_owned(),
            "--use-repo-gba-bios".to_owned(),
        ],
        Path::new("C:/Projects/Dolrus/dolrus"),
    )
    .unwrap();

    assert_eq!(
        command,
        AppDesktopCommand::OpenGbaRoms {
            open_targets: vec![AppDesktopGbaOpenTarget::GameLibraryQuery(
                "Golden Sun.gba".to_owned()
            )],
            use_repo_gba_bios: true,
            html_viewer_output_file_path: None,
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
        "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before a launch override"
    );
}

#[test]
fn parse_rejects_a_repo_bios_opt_in_without_an_open_query() {
    let error = AppDesktopCommand::parse(&["--use-repo-gba-bios".to_owned()], Path::new("C:/Projects/Dolrus/dolrus")).unwrap_err();

    assert_eq!(
        error.message(),
        "app-desktop expected at least one --open-game-library-gba-rom or --open-gba-rom-file before a launch override"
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
            use_repo_gba_bios: false,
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

#[cfg(feature = "gc-wii")]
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
