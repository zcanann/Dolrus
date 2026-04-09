use std::fmt::Write as _;
use std::path::Path;

use crate::app_desktop_gba_cli_command::{build_app_desktop_cargo_command_line, build_repo_gba_multi_open_command_line, build_repo_gba_open_command_line};
use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan};

pub fn format_gba_browse_catalog(browse_catalog: &AppDesktopGbaBrowseCatalog) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA browse catalog.\nGBA ROMs: {}.",
        browse_catalog.rom_entries().len()
    );

    for (entry_index, browse_entry) in browse_catalog.rom_entries().iter().enumerate() {
        let save_status = if browse_entry.cartridge_save_file_exists() { "present" } else { "missing" };
        let _ = write!(
            formatted_output,
            "\ngba-rom-entry index={} file={} save={} rom-path={} save-path={}",
            entry_index,
            browse_entry.cartridge_rom_file_name(),
            save_status,
            browse_entry.cartridge_rom_file_path().display(),
            browse_entry.cartridge_save_file_path().display(),
        );
    }

    let _ = write!(
        formatted_output,
        "\ncopy-ready-command label=desktop-browse command={}",
        build_app_desktop_cargo_command_line(&[])
    );
    formatted_output.push_str(&format_repo_launch_commands(browse_catalog));

    if !browse_catalog.rom_entries().is_empty() {
        formatted_output.push_str(
            "\nEnter one or more browse indexes at the no-argument prompt, type 'pick' for a native ROM file dialog, use file=PATH for direct ROM files, or use --open-game-library-gba-rom QUERY / --open-gba-rom-file PATH to turn selections into the current HTML-backed GBA launch plan.",
        );
    }

    formatted_output
}

pub fn format_gba_launch_execution(
    launch_plan: &AppDesktopGbaLaunchPlan,
    opened_html_viewer_file_path: &Path,
    headless_output: &str,
) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA launch completed.\nGBA consoles: {}.\nhtml-viewer-output path={}\nviewer-status opened-in-default-browser",
        launch_plan.console_launch_plans().len(),
        opened_html_viewer_file_path.display(),
    );

    for console_launch_plan in launch_plan.console_launch_plans() {
        let _ = write!(
            formatted_output,
            "\nlaunch-console console={} bios={} rom={} save-output={}",
            console_launch_plan.console_index(),
            console_launch_plan.bios_file_path().display(),
            console_launch_plan.cartridge_rom_file_path().display(),
            console_launch_plan.cartridge_save_output_file_path().display(),
        );
    }

    let _ = write!(formatted_output, "\nheadless-launch {}", build_gba_headless_bridge_command_line(launch_plan));

    if !headless_output.is_empty() {
        let _ = write!(formatted_output, "\nheadless-output\n{headless_output}");
    }

    formatted_output
}

pub fn format_gba_browse_status_surface_opened(
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    opened_html_surface_file_path: &Path,
) -> String {
    let present_save_count = browse_catalog
        .rom_entries()
        .iter()
        .filter(|browse_entry| browse_entry.cartridge_save_file_exists())
        .count();

    format!(
        "Dolrus desktop GBA browse surface opened.\nGBA ROMs: {}.\nSaves present: {}.\nhtml-browse-surface path={}\nbrowse-surface-status opened-in-default-browser{}\nNo GBA launch requested.",
        browse_catalog.rom_entries().len(),
        present_save_count,
        opened_html_surface_file_path.display(),
        format_browse_follow_up_commands(browse_catalog),
    )
}

pub fn format_gba_failure_surface_opened(
    failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec,
    opened_html_surface_file_path: &Path,
) -> String {
    format!(
        "Dolrus desktop GBA failure surface opened.\nFailure phase: {}.\nhtml-failure-surface path={}\nfailure-surface-status opened-in-default-browser\nFailure reason: {}.{}",
        failure_surface_spec.failure_phase(),
        opened_html_surface_file_path.display(),
        failure_surface_spec.failure_message(),
        format_failure_follow_up_commands(failure_surface_spec),
    )
}

pub fn format_gba_failure_surface_written(
    failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec,
    written_html_surface_file_path: &Path,
) -> String {
    format!(
        "Dolrus desktop GBA failure surface written.\nFailure phase: {}.\nhtml-failure-surface path={}\nfailure-surface-status manual-open-required\nFailure reason: {}.{}",
        failure_surface_spec.failure_phase(),
        written_html_surface_file_path.display(),
        failure_surface_spec.failure_message(),
        format_failure_follow_up_commands(failure_surface_spec),
    )
}

fn format_browse_follow_up_commands(browse_catalog: &AppDesktopGbaBrowseCatalog) -> String {
    format!(
        "\ncopy-ready-command label=desktop-browse command={}{}",
        build_app_desktop_cargo_command_line(&[]),
        format_repo_launch_commands(browse_catalog),
    )
}

fn format_failure_follow_up_commands(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "\ncopy-ready-command label=desktop-retry command={}",
        failure_surface_spec.requested_cargo_command_line()
    );

    if let Some(attempted_headless_command_line) = failure_surface_spec.attempted_headless_command_line() {
        let _ = write!(
            formatted_output,
            "\ncopy-ready-command label=headless-launch command={attempted_headless_command_line}"
        );
    }

    if let Some(browse_catalog) = failure_surface_spec.browse_catalog() {
        formatted_output.push_str(&format_browse_follow_up_commands(browse_catalog));
    }

    formatted_output
}

fn format_repo_launch_commands(browse_catalog: &AppDesktopGbaBrowseCatalog) -> String {
    let Some(first_browse_entry) = browse_catalog.rom_entries().first() else {
        return String::new();
    };

    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "\ncopy-ready-command label=exact-repo-launch command={}",
        build_repo_gba_open_command_line(first_browse_entry.cartridge_rom_file_name())
    );

    if browse_catalog.rom_entries().len() >= 2 {
        let exact_rom_queries = browse_catalog
            .rom_entries()
            .iter()
            .take(2)
            .map(|browse_entry| browse_entry.cartridge_rom_file_name())
            .collect::<Vec<_>>();
        let _ = write!(
            formatted_output,
            "\ncopy-ready-command label=two-console-repo-launch command={}",
            build_repo_gba_multi_open_command_line(&exact_rom_queries)
        );
    }

    formatted_output
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use crate::{
        AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan,
        format_gba_browse_catalog, format_gba_browse_status_surface_opened, format_gba_failure_surface_opened, format_gba_failure_surface_written,
        format_gba_launch_execution,
    };

    #[test]
    fn format_gba_browse_catalog_reports_save_presence_for_each_entry() {
        let browse_catalog = AppDesktopGbaBrowseCatalog {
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
        };

        let formatted_output = format_gba_browse_catalog(&browse_catalog);

        assert!(formatted_output.contains("GBA ROMs: 2."));
        assert!(formatted_output.contains("\ngba-rom-entry index=0 file=Golden Sun.gba save=missing"));
        assert!(formatted_output.contains("\ngba-rom-entry index=1 file=Metroid Fusion.gba save=present"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert!(formatted_output.contains(
            "\ncopy-ready-command label=two-console-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\" --open-game-library-gba-rom \"Metroid Fusion.gba\""
        ));
    }

    #[test]
    fn format_gba_launch_execution_reports_the_completed_headless_bridge_output() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin"),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            html_viewer_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
        };

        let formatted_output = format_gba_launch_execution(
            &launch_plan,
            Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            "Published frames: 1.\nhtml-viewer-output path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html",
        );

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 1."));
    }

    #[test]
    fn format_gba_browse_status_surface_opened_reports_the_browser_opened_status() {
        let browse_catalog = AppDesktopGbaBrowseCatalog {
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
        };

        let formatted_output = format_gba_browse_status_surface_opened(&browse_catalog, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-browse.html"));

        assert!(formatted_output.contains("Dolrus desktop GBA browse surface opened."));
        assert!(formatted_output.contains("\nGBA ROMs: 2."));
        assert!(formatted_output.contains("\nSaves present: 1."));
        assert!(formatted_output.contains("\nhtml-browse-surface path=C:/Projects/Dolrus/captures/app-desktop-gba-browse.html"));
        assert!(formatted_output.contains("\nbrowse-surface-status opened-in-default-browser"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert!(formatted_output.contains(
            "\ncopy-ready-command label=two-console-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\" --open-game-library-gba-rom \"Metroid Fusion.gba\""
        ));
        assert!(formatted_output.ends_with("No GBA launch requested."));
    }

    #[test]
    fn format_gba_failure_surface_opened_reports_the_browser_opened_status() {
        let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
            &["--open-gba-rom-file".to_owned(), "missing.gba".to_owned()],
            "launch setup",
            "app-desktop could not open the direct GBA ROM file",
            vec![PathBuf::from("C:/Projects/Dolrus/missing.gba")],
            None,
            Some(AppDesktopGbaBrowseCatalog {
                rom_entries: vec![AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                    cartridge_save_file_exists: false,
                }],
            }),
        );

        let formatted_output = format_gba_failure_surface_opened(&failure_surface_spec, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-failure.html"));

        assert!(formatted_output.contains("Dolrus desktop GBA failure surface opened."));
        assert!(formatted_output.contains("\nFailure phase: launch setup."));
        assert!(formatted_output.contains("\nhtml-failure-surface path=C:/Projects/Dolrus/captures/app-desktop-gba-failure.html"));
        assert!(formatted_output.contains("\nfailure-surface-status opened-in-default-browser"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop -- --open-gba-rom-file missing.gba"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
    }

    #[test]
    fn format_gba_failure_surface_written_reports_manual_open_status() {
        let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
            &[],
            "browse surface open",
            "platform-browser-launch could not open the HTML viewer file",
            Vec::new(),
            None,
            None,
        );

        let formatted_output = format_gba_failure_surface_written(&failure_surface_spec, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-failure.html"));

        assert!(formatted_output.contains("Dolrus desktop GBA failure surface written."));
        assert!(formatted_output.contains("\nFailure phase: browse surface open."));
        assert!(formatted_output.contains("\nfailure-surface-status manual-open-required"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop --"));
    }
}
