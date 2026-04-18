use crate::app_desktop_gba_cli_command::{
    build_app_desktop_cargo_command_line, build_direct_gba_cartridge_inspect_command_line, build_repo_gba_cartridge_inspect_command_line,
    build_repo_gba_multi_open_command_line, build_repo_gba_open_command_line,
};
use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan, AppDesktopGbaViewerOpenStatus};
use std::fmt::Write as _;

pub fn format_gba_launch_execution(
    launch_plan: &AppDesktopGbaLaunchPlan,
    headless_output: &str,
    viewer_open_status: &AppDesktopGbaViewerOpenStatus,
) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA launch completed.\nGBA consoles: {}.",
        launch_plan.console_launch_plans().len(),
    );
    for render_output_summary_line in launch_plan.render_output_summary_lines() {
        let _ = write!(formatted_output, "\n{render_output_summary_line}");
    }

    for console_launch_plan in launch_plan.console_launch_plans() {
        let formatted_bios_path = console_launch_plan
            .bios_file_path()
            .map(|bios_file_path| bios_file_path.display().to_string())
            .unwrap_or_else(|| "<none>".to_owned());
        let formatted_save_file_path = console_launch_plan
            .cartridge_save_file_path()
            .map(|cartridge_save_file_path| cartridge_save_file_path.display().to_string())
            .unwrap_or_else(|| "<none>".to_owned());
        let _ = write!(
            formatted_output,
            "\nlaunch-console console={} bios={} rom={} save-input={} save-output={}",
            console_launch_plan.console_index(),
            formatted_bios_path,
            console_launch_plan.cartridge_rom_file_path().display(),
            formatted_save_file_path,
            console_launch_plan.cartridge_save_output_file_path().display(),
        );
    }

    let _ = write!(formatted_output, "\nheadless-launch {}", build_gba_headless_bridge_command_line(launch_plan));
    match viewer_open_status {
        AppDesktopGbaViewerOpenStatus::Opened {
            viewer_kind_label,
            command_line,
        } => {
            let _ = write!(
                formatted_output,
                "\nviewer-open kind={} status=opened command={command_line}",
                viewer_kind_label
            );
        }
        AppDesktopGbaViewerOpenStatus::OpenedWithFallback {
            viewer_kind_label,
            fallback_from_viewer_kind_label,
            fallback_failure_message,
            command_line,
        } => {
            let _ = write!(
                formatted_output,
                "\nviewer-open kind={} status=opened fallback-from={} reason={} command={command_line}",
                viewer_kind_label, fallback_from_viewer_kind_label, fallback_failure_message,
            );
        }
        AppDesktopGbaViewerOpenStatus::Failed {
            viewer_kind_label,
            failure_message,
        } => {
            let _ = write!(
                formatted_output,
                "\nviewer-open kind={} status=failed reason={failure_message}",
                viewer_kind_label
            );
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
        if let Some(inspect_command_line) = build_single_console_launch_plan_inspect_command_line(attempted_launch_plan) {
            let _ = write!(formatted_output, "\ncopy-ready-command label=headless-inspect command={inspect_command_line}");
        }
    } else if let Some(attempted_rom_file_path) = failure_surface_spec.attempted_rom_file_paths().first()
        && failure_surface_spec.attempted_rom_file_paths().len() == 1
    {
        let _ = write!(
            formatted_output,
            "\ncopy-ready-command label=headless-inspect command={}",
            build_direct_gba_cartridge_inspect_command_line(attempted_rom_file_path, None)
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
        build_repo_gba_open_command_line(first_browse_entry.cartridge_rom_query())
    );
    let _ = write!(
        formatted_output,
        "\ncopy-ready-command label=exact-repo-inspect command={}",
        build_repo_gba_cartridge_inspect_command_line(first_browse_entry.cartridge_rom_query(), first_browse_entry.cartridge_save_file_exists())
    );

    if browse_catalog.rom_entries().len() >= 2 {
        let exact_rom_queries = browse_catalog
            .rom_entries()
            .iter()
            .take(2)
            .map(|browse_entry| browse_entry.cartridge_rom_query())
            .collect::<Vec<_>>();
        let _ = write!(
            formatted_output,
            "\ncopy-ready-command label=two-console-repo-launch command={}",
            build_repo_gba_multi_open_command_line(&exact_rom_queries)
        );
    }

    formatted_output
}

fn build_single_console_launch_plan_inspect_command_line(launch_plan: &AppDesktopGbaLaunchPlan) -> Option<String> {
    let [console_launch_plan] = launch_plan.console_launch_plans() else {
        return None;
    };

    Some(build_direct_gba_cartridge_inspect_command_line(
        console_launch_plan.cartridge_rom_file_path(),
        console_launch_plan.cartridge_save_file_path(),
    ))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::{
        AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaFailureSurfaceSpec, AppDesktopGbaLaunchPlan,
        AppDesktopGbaRenderOutputKind, AppDesktopGbaViewerOpenStatus, format_gba_failure_report, format_gba_launch_execution,
    };

    #[test]
    fn format_gba_launch_execution_reports_the_completed_headless_bridge_output() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav")),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            bitmap_output_file_path: None,
        };

        let formatted_output = format_gba_launch_execution(
            &launch_plan,
            "Published frames: 1.\nrender-output kind=html path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html",
            &AppDesktopGbaViewerOpenStatus::Opened {
                viewer_kind_label: "html",
                command_line: "browser path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            },
        );

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nrender-output kind=html path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
        assert!(formatted_output.contains(
            "\nlaunch-console console=0 bios=C:/Projects/Dolrus/game_library/gba_bios.bin rom=C:/Projects/Dolrus/game_library/gba/Golden Sun.gba save-input=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav save-output=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"
        ));
        assert!(formatted_output.contains("\nviewer-open kind=html status=opened"));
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
                    cartridge_rom_query: "Golden Sun.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                    cartridge_save_file_exists: false,
                    inspection: None,
                    inspection_error_message: None,
                }],
                unavailable_reason: None,
            }),
        );

        let formatted_output = format_gba_failure_report(&failure_surface_spec);

        assert!(formatted_output.contains("Dolrus desktop GBA failure."));
        assert!(formatted_output.contains("\nFailure phase: launch setup."));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-retry command=cargo run -q -p app-desktop -- --open-gba-rom-file missing.gba"));
        assert!(formatted_output.contains("\ncopy-ready-command label=headless-inspect command="));
        assert!(formatted_output.contains("gba-cartridge-inspect"));
        assert!(formatted_output.contains("C:/Projects/Dolrus/missing.gba"));
        assert!(formatted_output.contains("\ncopy-ready-command label=desktop-browse command=cargo run -q -p app-desktop --"));
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-launch command=cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"")
        );
        assert!(
            formatted_output
                .contains("\ncopy-ready-command label=exact-repo-inspect command=cargo run -q -p app-headless -- gba-cartridge-inspect --game-library-gba-rom \"Golden Sun.gba\"")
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
                    bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav")),
                    cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                }],
                render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
                render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
                bitmap_output_file_path: None,
            }),
            None,
        );

        let formatted_output = format_gba_failure_report(&failure_surface_spec);

        assert!(formatted_output.contains("\ncopy-ready-command label=headless-launch command=cargo run -q -p app-headless -- gba-linked-run --gba-count 1"));
        assert!(formatted_output.contains("\ncopy-ready-command label=headless-inspect command="));
        assert!(formatted_output.contains("gba-cartridge-inspect"));
        assert!(formatted_output.contains("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"));
        assert!(formatted_output.contains("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"));
    }

    #[test]
    fn format_gba_failure_report_quotes_headless_launch_commands_with_spaced_paths() {
        let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
            &[
                "--open-gba-rom-file".to_owned(),
                "C:/Projects/Dolrus/roms/Mario & Luigi.gba".to_owned(),
            ],
            "launch execution",
            "headless bridge failed",
            vec![PathBuf::from("C:/Projects/Dolrus/roms/Mario & Luigi.gba")],
            Some(AppDesktopGbaLaunchPlan {
                console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                    console_index: 0,
                    bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba bios.bin")),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/roms/Mario & Luigi.gba"),
                    cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/roms/Mario & Luigi.sav")),
                    cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/roms/Mario & Luigi.sav"),
                }],
                render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
                render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app desktop session.bmp"),
                bitmap_output_file_path: None,
            }),
            None,
        );

        let formatted_output = format_gba_failure_report(&failure_surface_spec);

        assert!(formatted_output.contains(
            "\ncopy-ready-command label=headless-launch command=cargo run -q -p app-headless -- gba-linked-run --gba-count 1 --visible-frame-publications 1 --render-bitmap-file \"C:/Projects/Dolrus/captures/app desktop session.bmp\""
        ));
        assert!(formatted_output.contains(
            "\ncopy-ready-command label=headless-inspect command=cargo run -q -p app-headless -- gba-cartridge-inspect --cartridge-rom-file \"C:/Projects/Dolrus/roms/Mario & Luigi.gba\" --cartridge-save-file \"C:/Projects/Dolrus/roms/Mario & Luigi.sav\""
        ));
        assert!(formatted_output.contains("--cartridge-rom-file \"0=C:/Projects/Dolrus/roms/Mario & Luigi.gba\""));
        assert!(formatted_output.contains("--cartridge-save-file \"0=C:/Projects/Dolrus/roms/Mario & Luigi.sav\""));
    }

    #[test]
    fn format_gba_launch_execution_reports_skip_bios_launches_without_a_bios_path() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: None,
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
            bitmap_output_file_path: None,
        };

        let formatted_output = format_gba_launch_execution(
            &launch_plan,
            "Published frames: 1.",
            &AppDesktopGbaViewerOpenStatus::Failed {
                viewer_kind_label: "bitmap",
                failure_message: "viewer spawn failed".to_owned(),
            },
        );

        assert!(formatted_output.contains(
            "\nlaunch-console console=0 bios=<none> rom=C:/Projects/Dolrus/game_library/gba/Golden Sun.gba save-input=<none> save-output=C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"
        ));
    }

    #[test]
    fn format_gba_launch_execution_reports_bitmap_fallback_after_browser_open_failure() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin")),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: Some(PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav")),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
            render_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            bitmap_output_file_path: Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp")),
        };

        let formatted_output = format_gba_launch_execution(
            &launch_plan,
            "Published frames: 1.",
            &AppDesktopGbaViewerOpenStatus::OpenedWithFallback {
                viewer_kind_label: "bitmap",
                fallback_from_viewer_kind_label: "html",
                fallback_failure_message: "browser unavailable".to_owned(),
                command_line: "cargo run -q -p app-desktop -- view-gba-bitmap-capture C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            },
        );

        assert!(formatted_output.contains("\nRender output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
        assert!(formatted_output.contains("\nRender output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
        assert!(
            formatted_output.contains(
                "\nviewer-open kind=bitmap status=opened fallback-from=html reason=browser unavailable command=cargo run -q -p app-desktop -- view-gba-bitmap-capture C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"
            )
        );
    }
}
