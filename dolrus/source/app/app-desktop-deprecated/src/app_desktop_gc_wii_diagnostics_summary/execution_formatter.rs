use std::fmt::Write as _;
use std::path::Path;

use common_filesystem::GcWiiDiscDiagnosticsManifest;

use super::summary_data::AppDesktopGcWiiDiscDiagnosticsSummary;
use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_command_line::build_command_line_from_tokens;
use crate::app_desktop_gc_wii_headless_bridge::build_gc_wii_headless_bridge_command_line;
use crate::app_desktop_gc_wii_path_recovery::{normalize_gc_wii_directory_path, normalize_gc_wii_file_path};
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

pub fn format_gc_wii_disc_diagnostics_execution(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    diagnostics_manifest: &GcWiiDiscDiagnosticsManifest,
    diagnostics_summary: &AppDesktopGcWiiDiscDiagnosticsSummary,
    headless_output: &str,
) -> String {
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let recovered_disc_file_path = normalize_gc_wii_file_path(diagnostics_plan.disc_file_path(), repository_root.as_deref());
    let recovered_diagnostics_directory_path = normalize_gc_wii_directory_path(diagnostics_manifest.diagnostics_directory_path(), repository_root.as_deref());
    let recovered_manifest_file_path = normalize_gc_wii_file_path(&diagnostics_manifest.manifest_json_path(), repository_root.as_deref());
    let recovered_inspection_json_file_path = normalize_gc_wii_file_path(&diagnostics_manifest.inspection_json_path(), repository_root.as_deref());
    let recovered_boot_state_json_file_path = normalize_gc_wii_file_path(&diagnostics_manifest.boot_state_json_path(), repository_root.as_deref());
    let recovered_main_dol_step_json_file_path = normalize_gc_wii_file_path(&diagnostics_manifest.main_dol_step_json_path(), repository_root.as_deref());
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GC/Wii diagnostics completed.\nconsole={} disc-id={} title={}\ndisc path={}\ndiagnostics-directory path={}",
        diagnostics_summary.console_name(),
        diagnostics_summary.disc_id(),
        diagnostics_summary.game_title(),
        recovered_disc_file_path.display(),
        recovered_diagnostics_directory_path.display(),
    );
    let _ = write!(
        formatted_output,
        "\nboot program-counter={} main-dol stop-reason={}",
        diagnostics_summary.boot_program_counter_hex(),
        diagnostics_summary.main_dol_stop_reason(),
    );
    let _ = write!(
        formatted_output,
        "\nbundle-settings apploader-callback-limit={} main-dol-instructions={} main-dol-trace-instructions={} main-dol-read-capture-limit={} main-dol-write-capture-limit={} main-dol-capture-address-range={} wii-common-key-indexes={}",
        diagnostics_manifest.maximum_apploader_callback_instruction_count,
        diagnostics_manifest.main_dol_instruction_count,
        diagnostics_manifest.main_dol_trace_instruction_count,
        diagnostics_manifest.main_dol_read_capture_limit,
        diagnostics_manifest.main_dol_write_capture_limit,
        format_capture_address_range(diagnostics_manifest),
        format_common_key_indexes(diagnostics_manifest),
    );
    let _ = write!(
        formatted_output,
        "\nartifact manifest path={}\nartifact inspection path={}\nartifact boot-state path={}\nartifact main-dol-step path={}",
        recovered_manifest_file_path.display(),
        recovered_inspection_json_file_path.display(),
        recovered_boot_state_json_file_path.display(),
        recovered_main_dol_step_json_file_path.display(),
    );
    let _ = write!(
        formatted_output,
        "\ncopy-ready-command label=desktop-retry command={}\ncopy-ready-command label=headless-launch command={}",
        build_gc_wii_desktop_retry_command_line(diagnostics_plan),
        build_gc_wii_headless_bridge_command_line(diagnostics_plan),
    );

    if !headless_output.is_empty() {
        let _ = write!(formatted_output, "\nheadless-output\n{headless_output}");
    }

    formatted_output
}

fn build_gc_wii_desktop_retry_command_line(diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan) -> String {
    build_command_line_from_tokens(
        ["cargo", "run", "-q", "-p", "app-desktop", "--"]
            .into_iter()
            .chain(
                diagnostics_plan
                    .to_headless_command_arguments()
                    .iter()
                    .map(String::as_str),
            ),
    )
}

fn format_capture_address_range(diagnostics_manifest: &GcWiiDiscDiagnosticsManifest) -> String {
    match (
        diagnostics_manifest
            .main_dol_capture_address_range_start_hex
            .as_deref(),
        diagnostics_manifest
            .main_dol_capture_address_range_end_exclusive_hex
            .as_deref(),
    ) {
        (Some(start_address), Some(end_address_exclusive)) => {
            format!("[{start_address}, {end_address_exclusive})")
        }
        _ => "<none>".to_owned(),
    }
}

fn format_common_key_indexes(diagnostics_manifest: &GcWiiDiscDiagnosticsManifest) -> String {
    if diagnostics_manifest.wii_common_key_indexes.is_empty() {
        return "<none>".to_owned();
    }

    diagnostics_manifest
        .wii_common_key_indexes
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::format_gc_wii_disc_diagnostics_execution;
    use crate::app_desktop_gc_wii_diagnostics_summary::test_support::{
        create_temporary_diagnostics_directory, create_temporary_repository_layout, write_diagnostics_bundle, write_diagnostics_bundle_with_manifest,
    };
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan, load_gc_wii_disc_diagnostics_summary};

    #[test]
    fn format_gc_wii_disc_diagnostics_execution_reports_copy_ready_commands_and_artifact_paths() {
        let temporary_directory = create_temporary_diagnostics_directory("format");
        let diagnostics_manifest = write_diagnostics_bundle(&temporary_directory, "Wii", "RMGE01", "Mario Galaxy");
        let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(temporary_directory.as_path(), &diagnostics_manifest).unwrap();
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
                .with_diagnostics_directory_path(temporary_directory.join("captures"))
                .with_main_dol_instruction_count(18)
                .with_main_dol_trace_instruction_count(4)
                .with_main_dol_read_capture_limit(3)
                .with_main_dol_write_capture_limit(2)
                .with_main_dol_capture_address_range(0x8000_3200, 0x8000_3210)
                .with_wii_common_key(1, [0x42; 16]),
        )
        .unwrap();

        let formatted_output = format_gc_wii_disc_diagnostics_execution(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            &diagnostics_manifest,
            &diagnostics_summary,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.",
        );

        assert!(formatted_output.contains("Dolrus desktop GC/Wii diagnostics completed."));
        assert!(formatted_output.contains("console=Wii disc-id=RMGE01 title=Mario Galaxy"));
        assert!(formatted_output.contains("boot program-counter=0x80003100"));
        assert!(formatted_output.contains("main-dol stop-reason=reached instruction limit"));
        assert!(formatted_output.contains("main-dol-capture-address-range=[0x80003200, 0x80003210)"));
        assert!(formatted_output.contains("wii-common-key-indexes=1"));
        assert!(formatted_output.contains("copy-ready-command label=desktop-retry command=cargo run -q -p app-desktop -- gc-wii-disc-diagnostics"));
        assert!(formatted_output.contains("copy-ready-command label=headless-launch command=cargo run -q -p app-headless -- gc-wii-disc-diagnostics"));
        assert!(formatted_output.contains("headless-output\nDolrus headless GC/Wii disc diagnostics bundle completed."));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn format_gc_wii_disc_diagnostics_execution_recovers_stale_repo_relative_bundle_paths() {
        let temporary_repository_root = create_temporary_repository_layout("format-stale-repo-paths");
        let working_directory = temporary_repository_root.join("dolrus");
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        let diagnostics_manifest = write_diagnostics_bundle_with_manifest(
            &diagnostics_directory_path,
            "X:/old-root/discs/Mario Galaxy.iso",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics/inspection.json",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics/boot-state.json",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics/main-dol-step.json",
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(&working_directory, &diagnostics_manifest).unwrap();
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            &working_directory,
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("X:/old-root/discs/Mario Galaxy.iso"))
                .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
                .with_main_dol_instruction_count(18)
                .with_main_dol_trace_instruction_count(4)
                .with_main_dol_read_capture_limit(3)
                .with_main_dol_write_capture_limit(2)
                .with_main_dol_capture_address_range(0x8000_3200, 0x8000_3210)
                .with_wii_common_key(1, [0x42; 16]),
        )
        .unwrap();

        let formatted_output = format_gc_wii_disc_diagnostics_execution(
            &working_directory,
            &diagnostics_plan,
            &diagnostics_manifest,
            &diagnostics_summary,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.",
        );

        assert!(formatted_output.contains(&format!(
            "disc path={}",
            temporary_repository_root
                .join("discs")
                .join("Mario Galaxy.iso")
                .display()
        )));
        assert!(formatted_output.contains(&format!("diagnostics-directory path={}", diagnostics_directory_path.display())));
        assert!(formatted_output.contains(&format!(
            "artifact manifest path={}",
            diagnostics_directory_path.join("manifest.json").display()
        )));
        assert!(formatted_output.contains(&format!(
            "artifact inspection path={}",
            diagnostics_directory_path.join("inspection.json").display()
        )));
        assert!(formatted_output.contains(&format!(
            "artifact boot-state path={}",
            diagnostics_directory_path.join("boot-state.json").display()
        )));
        assert!(formatted_output.contains(&format!(
            "artifact main-dol-step path={}",
            diagnostics_directory_path.join("main-dol-step.json").display()
        )));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }
}
