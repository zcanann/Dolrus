use crate::app_desktop_gba_cli_command::{build_app_desktop_cargo_command_line, build_repo_gba_multi_open_command_line, build_repo_gba_open_command_line};
use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaViewerSpawnStatus};
use std::fmt::Write as _;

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
            "\nEnter one or more browse indexes at the no-argument prompt, type 'pick' for a native ROM file dialog, use file=PATH for direct ROM files, or use --open-game-library-gba-rom QUERY / --open-gba-rom-file PATH to turn selections into the current GBA launch plan.",
        );
    }

    formatted_output
}

pub fn format_gba_launch_execution(
    launch_plan: &AppDesktopGbaLaunchPlan,
    headless_output: &str,
    viewer_spawn_status: &AppDesktopGbaViewerSpawnStatus,
) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA launch completed.\nGBA consoles: {}.\nbitmap-output path={}",
        launch_plan.console_launch_plans().len(),
        launch_plan.bitmap_output_file_path().display(),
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
    match viewer_spawn_status {
        AppDesktopGbaViewerSpawnStatus::Spawned { command_line } => {
            let _ = write!(formatted_output, "\nnative-viewer status=spawned command={command_line}");
        }
        AppDesktopGbaViewerSpawnStatus::Failed { failure_message } => {
            let _ = write!(formatted_output, "\nnative-viewer status=failed reason={failure_message}");
        }
    }

    if !headless_output.is_empty() {
        let _ = write!(formatted_output, "\nheadless-output\n{headless_output}");
    }

    formatted_output
}

pub fn format_gba_failure_report(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA failure.\nFailure phase: {}.\nFailure reason: {}.",
        failure_surface_spec.failure_phase(),
        failure_surface_spec.failure_message(),
    );
    let _ = write!(
        formatted_output,
        "\ncopy-ready-command label=desktop-retry command={}",
        build_app_desktop_cargo_command_line(failure_surface_spec.requested_arguments())
    );

    if let Some(attempted_launch_plan) = failure_surface_spec.attempted_launch_plan() {
        let _ = write!(
            formatted_output,
            "\ncopy-ready-command label=headless-launch command={}",
            build_gba_headless_bridge_command_line(attempted_launch_plan)
        );
    }

    if let Some(browse_catalog) = failure_surface_spec.browse_catalog() {
        formatted_output.push_str(&format_browse_follow_up_commands(browse_catalog));
    }

    for attempted_rom_file_path in failure_surface_spec.attempted_rom_file_paths() {
        let _ = write!(formatted_output, "\nattempted-rom path={}", attempted_rom_file_path.display(),);
    }

    formatted_output
}

fn format_browse_follow_up_commands(browse_catalog: &AppDesktopGbaBrowseCatalog) -> String {
    format!(
        "\ncopy-ready-command label=desktop-browse command={}{}",
        build_app_desktop_cargo_command_line(&[]),
        format_repo_launch_commands(browse_catalog),
    )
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
    use std::path::PathBuf;

    use crate::{
        AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan,
        AppDesktopGbaViewerSpawnStatus, format_gba_browse_catalog, format_gba_failure_report, format_gba_launch_execution,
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
            bitmap_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
        };

        let formatted_output = format_gba_launch_execution(
            &launch_plan,
            "Published frames: 1.\nbitmap-output path=C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp",
            &AppDesktopGbaViewerSpawnStatus::Spawned {
                command_line:
                    "C:/Projects/Dolrus/dolrus/target/debug/app-desktop.exe --view-gba-bitmap-file C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"
                        .to_owned(),
            },
        );

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nbitmap-output path=C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
        assert!(formatted_output.contains("\nnative-viewer status=spawned"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 1."));
    }

    #[test]
    fn format_gba_failure_report_includes_retry_and_repo_commands() {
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

        let formatted_output = format_gba_failure_report(&failure_surface_spec);

        assert!(formatted_output.contains("Dolrus desktop GBA failure."));
        assert!(formatted_output.contains("\nFailure phase: launch setup."));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop -- --open-gba-rom-file missing.gba"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert!(formatted_output.contains("\nattempted-rom path=C:/Projects/Dolrus/missing.gba"));
    }

    #[test]
    fn format_gba_failure_report_includes_headless_launch_when_a_plan_exists() {
        let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
            &["--open-gba-rom-file".to_owned(), "Golden Sun.gba".to_owned()],
            "launch execution",
            "headless bridge failed",
            vec![PathBuf::from(
                "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
            )],
            Some(AppDesktopGbaLaunchPlan {
                console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                    console_index: 0,
                    bios_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin"),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                }],
                bitmap_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
            }),
            None,
        );

        let formatted_output = format_gba_failure_report(&failure_surface_spec);

        assert!(formatted_output.contains("\ncopy-ready-command label=headless-launch command=cargo run -q -p app-headless -- gba-linked-run --gba-count 1"));
    }
}
