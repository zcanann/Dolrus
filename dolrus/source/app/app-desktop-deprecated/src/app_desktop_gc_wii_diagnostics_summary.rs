use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::GcWiiDiscDiagnosticsManifest;
use serde_json::Value;

use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_command_line::build_command_line_from_tokens;
use crate::app_desktop_gc_wii_headless_bridge::build_gc_wii_headless_bridge_command_line;
use crate::app_desktop_gc_wii_path_recovery::{normalize_gc_wii_directory_path, normalize_gc_wii_file_path};
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGcWiiDiscDiagnosticsSummary {
    console_name: String,
    disc_id: String,
    game_title: String,
    boot_program_counter_hex: String,
    main_dol_stop_reason: String,
}

impl AppDesktopGcWiiDiscDiagnosticsSummary {
    pub fn console_name(&self) -> &str {
        &self.console_name
    }

    pub fn disc_id(&self) -> &str {
        &self.disc_id
    }

    pub fn game_title(&self) -> &str {
        &self.game_title
    }

    pub fn boot_program_counter_hex(&self) -> &str {
        &self.boot_program_counter_hex
    }

    pub fn main_dol_stop_reason(&self) -> &str {
        &self.main_dol_stop_reason
    }
}

pub fn load_gc_wii_disc_diagnostics_summary(
    working_directory: &Path,
    diagnostics_manifest: &GcWiiDiscDiagnosticsManifest,
) -> Result<AppDesktopGcWiiDiscDiagnosticsSummary, DolrusError> {
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let inspection_json = load_gc_wii_artifact_json(
        &normalize_gc_wii_file_path(&diagnostics_manifest.inspection_json_path(), repository_root.as_deref()),
        "inspection artifact",
    )?;
    let boot_state_json = load_gc_wii_artifact_json(
        &normalize_gc_wii_file_path(&diagnostics_manifest.boot_state_json_path(), repository_root.as_deref()),
        "boot-state artifact",
    )?;
    let main_dol_step_json = load_gc_wii_artifact_json(
        &normalize_gc_wii_file_path(&diagnostics_manifest.main_dol_step_json_path(), repository_root.as_deref()),
        "main-DOL-step artifact",
    )?;

    Ok(AppDesktopGcWiiDiscDiagnosticsSummary {
        console_name: read_required_string_field(&inspection_json, &["consoleName"], "inspection console name")?,
        disc_id: read_required_string_field(&inspection_json, &["header", "discId"], "inspection disc id")?,
        game_title: read_required_string_field(&inspection_json, &["header", "gameTitle"], "inspection game title")?,
        boot_program_counter_hex: read_required_string_field(&boot_state_json, &["launch", "programCounterHex"], "boot-state launch program counter")?,
        main_dol_stop_reason: read_required_string_field(&main_dol_step_json, &["launch", "runOutcome", "stopReason"], "main-DOL stop reason")?,
    })
}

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

fn load_gc_wii_artifact_json(
    artifact_file_path: &Path,
    artifact_label: &str,
) -> Result<Value, DolrusError> {
    let artifact_json = fs::read_to_string(artifact_file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not read the GC/Wii {artifact_label} '{}': {error}",
            artifact_file_path.display()
        ))
    })?;

    serde_json::from_str(&artifact_json).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not decode the GC/Wii {artifact_label} '{}': {error}",
            artifact_file_path.display()
        ))
    })
}

fn read_required_string_field(
    json_value: &Value,
    field_path: &[&str],
    field_label: &str,
) -> Result<String, DolrusError> {
    let mut current_value = json_value;
    for field_name in field_path {
        current_value = current_value
            .get(*field_name)
            .ok_or_else(|| DolrusError::new(format!("app-desktop could not find the GC/Wii {field_label} field '{}'", field_path.join("."))))?;
    }

    current_value.as_str().map(str::to_owned).ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop expected the GC/Wii {field_label} field '{}' to be a string",
            field_path.join(".")
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_filesystem::GcWiiDiscDiagnosticsManifest;

    use super::{AppDesktopGcWiiDiscDiagnosticsSummary, format_gc_wii_disc_diagnostics_execution, load_gc_wii_disc_diagnostics_summary};
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn load_gc_wii_disc_diagnostics_summary_reads_core_fields_from_the_bundle_artifacts() {
        let temporary_directory = create_temporary_diagnostics_directory("summary");
        let diagnostics_manifest = write_diagnostics_bundle(&temporary_directory, "GameCube", "GZLE01", "The Wind Waker");

        let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(temporary_directory.as_path(), &diagnostics_manifest).unwrap();

        assert_eq!(
            diagnostics_summary,
            AppDesktopGcWiiDiscDiagnosticsSummary {
                console_name: "GameCube".to_owned(),
                disc_id: "GZLE01".to_owned(),
                game_title: "The Wind Waker".to_owned(),
                boot_program_counter_hex: "0x80003100".to_owned(),
                main_dol_stop_reason: "reached instruction limit".to_owned(),
            }
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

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

    fn write_diagnostics_bundle(
        temporary_directory: &std::path::Path,
        console_name: &str,
        disc_id: &str,
        game_title: &str,
    ) -> GcWiiDiscDiagnosticsManifest {
        let diagnostics_directory_path = temporary_directory.join("captures");
        let inspection_json_file_path = diagnostics_directory_path.join("inspection.json");
        let boot_state_json_file_path = diagnostics_directory_path.join("boot-state.json");
        let main_dol_step_json_file_path = diagnostics_directory_path.join("main-dol-step.json");

        write_diagnostics_bundle_with_manifest(
            &diagnostics_directory_path,
            "C:/roms/disc.iso",
            &diagnostics_directory_path.display().to_string(),
            &inspection_json_file_path.display().to_string(),
            &boot_state_json_file_path.display().to_string(),
            &main_dol_step_json_file_path.display().to_string(),
            console_name,
            disc_id,
            game_title,
        )
    }

    fn write_diagnostics_bundle_with_manifest(
        diagnostics_directory_path: &Path,
        disc_file_path: &str,
        manifest_diagnostics_directory_path: &str,
        inspection_json_file_path: &str,
        boot_state_json_file_path: &str,
        main_dol_step_json_file_path: &str,
        console_name: &str,
        disc_id: &str,
        game_title: &str,
    ) -> GcWiiDiscDiagnosticsManifest {
        fs::create_dir_all(&diagnostics_directory_path).unwrap();
        let bundle_inspection_json_file_path = diagnostics_directory_path.join("inspection.json");
        let bundle_boot_state_json_file_path = diagnostics_directory_path.join("boot-state.json");
        let bundle_main_dol_step_json_file_path = diagnostics_directory_path.join("main-dol-step.json");

        fs::write(
            &bundle_inspection_json_file_path,
            format!(
                r#"{{
  "consoleName": "{console_name}",
  "header": {{
    "discId": "{disc_id}",
    "gameTitle": "{game_title}"
  }}
}}"#
            ),
        )
        .unwrap();
        fs::write(
            &bundle_boot_state_json_file_path,
            r#"{
  "launch": {
    "programCounterHex": "0x80003100"
  }
}"#,
        )
        .unwrap();
        fs::write(
            &bundle_main_dol_step_json_file_path,
            r#"{
  "launch": {
    "runOutcome": {
      "stopReason": "reached instruction limit"
    }
  }
}"#,
        )
        .unwrap();

        let diagnostics_manifest = GcWiiDiscDiagnosticsManifest {
            capture_format_version: 1,
            disc_file_path: disc_file_path.to_owned(),
            diagnostics_directory_path: manifest_diagnostics_directory_path.to_owned(),
            gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: 0x100,
            main_dol_instruction_count: 18,
            main_dol_trace_instruction_count: 4,
            main_dol_read_capture_limit: 3,
            main_dol_write_capture_limit: 2,
            main_dol_capture_address_range_start_hex: Some("0x80003200".to_owned()),
            main_dol_capture_address_range_end_exclusive_hex: Some("0x80003210".to_owned()),
            wii_common_key_indexes: vec![1],
            inspection_json_file_path: inspection_json_file_path.to_owned(),
            boot_state_json_file_path: boot_state_json_file_path.to_owned(),
            main_dol_step_json_file_path: main_dol_step_json_file_path.to_owned(),
        };
        let manifest_json_file_path = GcWiiDiscDiagnosticsManifest::manifest_json_file_path(diagnostics_directory_path);
        fs::write(&manifest_json_file_path, serde_json::to_string_pretty(&diagnostics_manifest).unwrap()).unwrap();

        diagnostics_manifest
    }

    fn create_temporary_diagnostics_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-desktop-gc-wii-summary-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }

        fs::create_dir_all(&temporary_directory).unwrap();
        temporary_directory
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!(
            "dolrus-app-desktop-gc-wii-summary-repo-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("discs")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
        fs::write(temporary_repository_root.join("discs").join("Mario Galaxy.iso"), [0u8; 32]).unwrap();

        temporary_repository_root
    }
}
