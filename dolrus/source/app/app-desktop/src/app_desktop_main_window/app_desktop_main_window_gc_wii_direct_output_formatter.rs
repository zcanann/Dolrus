use std::fmt::Write as _;
use std::path::Path;

use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_gc_wii_headless_bridge::{
    build_gc_wii_boot_state_headless_bridge_command_line, build_gc_wii_inspection_headless_bridge_command_line,
    build_gc_wii_main_dol_step_headless_bridge_command_line,
};
use crate::app_desktop_gc_wii_path_recovery::normalize_gc_wii_file_path;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

use super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind;

pub(crate) fn format_gc_wii_direct_execution_output(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
    launch_capture_json_file_path: Option<&Path>,
    headless_output: &str,
) -> String {
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let recovered_disc_file_path = normalize_gc_wii_file_path(diagnostics_plan.disc_file_path(), repository_root.as_deref());
    let recovered_launch_capture_json_file_path =
        launch_capture_json_file_path.map(|artifact_file_path| normalize_gc_wii_file_path(artifact_file_path, repository_root.as_deref()));
    let command_line = match direct_execution_kind {
        AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection => build_gc_wii_inspection_headless_bridge_command_line(diagnostics_plan),
        AppDesktopMainWindowGcWiiDirectExecutionKind::BootState => build_gc_wii_boot_state_headless_bridge_command_line(
            diagnostics_plan,
            launch_capture_json_file_path.unwrap_or_else(|| diagnostics_plan.diagnostics_directory_path()),
        ),
        AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep => build_gc_wii_main_dol_step_headless_bridge_command_line(
            diagnostics_plan,
            launch_capture_json_file_path.unwrap_or_else(|| diagnostics_plan.diagnostics_directory_path()),
        ),
    };
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "{}\ndisc path={}",
        direct_execution_kind.desktop_completion_heading(),
        recovered_disc_file_path.display(),
    );
    if let Some(recovered_launch_capture_json_file_path) = recovered_launch_capture_json_file_path {
        let _ = write!(formatted_output, "\nlaunch-capture path={}", recovered_launch_capture_json_file_path.display());
    }
    let _ = write!(
        formatted_output,
        "\ncopy-ready-command label={} command={command_line}",
        direct_execution_kind.copy_ready_command_label(),
    );
    if !headless_output.is_empty() {
        let _ = write!(formatted_output, "\nheadless-output\n{headless_output}");
    }

    formatted_output
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind;
    use super::format_gc_wii_direct_execution_output;
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn format_gc_wii_direct_execution_output_reports_the_inspection_command_and_headless_output() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario & Luigi.iso")),
        )
        .unwrap();

        let formatted_output = format_gc_wii_direct_execution_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection,
            None,
            "Dolrus headless GC/Wii disc inspection completed.",
        );

        assert!(formatted_output.contains("Dolrus desktop GC/Wii direct inspection completed."));
        assert!(formatted_output.contains("disc path=C:/roms/Mario & Luigi.iso"));
        assert!(formatted_output.contains(
            "copy-ready-command label=headless-inspect command=cargo run -q -p app-headless -- gc-wii-disc-inspect --disc-file \"C:/roms/Mario & Luigi.iso\""
        ));
        assert!(formatted_output.contains("headless-output\nDolrus headless GC/Wii disc inspection completed."));
        assert!(!formatted_output.contains("launch-capture path="));
    }

    #[test]
    fn format_gc_wii_direct_execution_output_reports_the_launch_capture_artifact_for_boot_state() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc ipl.bin")),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/gc wii/direct boot state.json");

        let formatted_output = format_gc_wii_direct_execution_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            AppDesktopMainWindowGcWiiDirectExecutionKind::BootState,
            Some(launch_capture_json_file_path),
            "Dolrus headless GC/Wii disc boot-state capture completed.",
        );

        assert!(formatted_output.contains("Dolrus desktop GC/Wii direct boot-state capture completed."));
        assert!(formatted_output.contains("disc path=C:/roms/Mario Galaxy.iso"));
        assert!(formatted_output.contains("launch-capture path=C:/captures/gc wii/direct boot state.json"));
        assert!(formatted_output.contains(
            "copy-ready-command label=headless-boot-state command=cargo run -q -p app-headless -- gc-wii-disc-boot-state --disc-file \"C:/roms/Mario Galaxy.iso\" --gamecube-ipl-file \"C:/roms/gc ipl.bin\" --max-apploader-callback-instructions 256 --launch-capture-json-file \"C:/captures/gc wii/direct boot state.json\""
        ));
    }

    #[test]
    fn format_gc_wii_direct_execution_output_quotes_spaced_main_dol_artifact_paths() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")).with_main_dol_instruction_count(18),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/gc wii/direct main dol.json");

        let formatted_output = format_gc_wii_direct_execution_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep,
            Some(launch_capture_json_file_path),
            "Dolrus headless GC/Wii disc main-DOL step completed.",
        );

        assert!(formatted_output.contains("Dolrus desktop GC/Wii direct main-DOL step completed."));
        assert!(formatted_output.contains("launch-capture path=C:/captures/gc wii/direct main dol.json"));
        assert!(formatted_output.contains(
            "copy-ready-command label=headless-main-dol-step command=cargo run -q -p app-headless -- gc-wii-disc-main-dol-step --disc-file \"C:/roms/Mario Galaxy.iso\" --max-apploader-callback-instructions 256 --main-dol-instructions 18 --main-dol-trace-instructions 0 --main-dol-read-capture-limit 0 --main-dol-write-capture-limit 0 --launch-capture-json-file \"C:/captures/gc wii/direct main dol.json\""
        ));
    }
}
