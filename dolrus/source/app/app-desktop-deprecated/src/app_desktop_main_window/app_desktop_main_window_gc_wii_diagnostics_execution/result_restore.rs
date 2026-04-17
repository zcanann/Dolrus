use std::path::Path;

use common_errors::DolrusError;

use super::result_data::AppDesktopMainWindowGcWiiDiagnosticsResult;
use crate::app_desktop_gc_wii_path_recovery::restore_first_gc_wii_file_path;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};
use crate::{
    AppDesktopGcWiiDiscDiagnosticsPlan, format_gc_wii_disc_diagnostics_execution, load_gc_wii_disc_diagnostics_manifest_for_plan,
    load_gc_wii_disc_diagnostics_summary,
};

pub(crate) fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    headless_output: String,
) -> Result<AppDesktopMainWindowGcWiiDiagnosticsResult, DolrusError> {
    let diagnostics_manifest = load_gc_wii_disc_diagnostics_manifest_for_plan(working_directory, &diagnostics_plan)?;
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let diagnostics_plan = restore_gc_wii_disc_diagnostics_plan_file_paths(
        diagnostics_plan,
        &diagnostics_manifest.disc_file_path,
        diagnostics_manifest.gamecube_ipl_file_path.as_deref(),
        repository_root.as_deref(),
    );
    let diagnostics_plan = restore_gc_wii_diagnostics_directory_path(diagnostics_plan, diagnostics_manifest.diagnostics_directory_path());
    let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(working_directory, &diagnostics_manifest)?;
    let formatted_output = format_gc_wii_disc_diagnostics_execution(
        working_directory,
        &diagnostics_plan,
        &diagnostics_manifest,
        &diagnostics_summary,
        &headless_output,
    );

    Ok(AppDesktopMainWindowGcWiiDiagnosticsResult {
        diagnostics_plan,
        diagnostics_manifest,
        diagnostics_summary,
        headless_output,
        formatted_output,
    })
}

fn restore_gc_wii_disc_diagnostics_plan_file_paths(
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    manifest_disc_file_path: &str,
    manifest_gamecube_ipl_file_path: Option<&str>,
    repository_root: Option<&Path>,
) -> AppDesktopGcWiiDiscDiagnosticsPlan {
    let restored_disc_file_path = restore_first_gc_wii_file_path(
        [
            diagnostics_plan.disc_file_path(),
            Path::new(manifest_disc_file_path),
        ],
        repository_root,
    )
    .unwrap_or_else(|| diagnostics_plan.disc_file_path().to_path_buf());
    let restored_gamecube_ipl_file_path = restore_first_gc_wii_file_path(
        diagnostics_plan
            .gamecube_ipl_file_path()
            .into_iter()
            .chain(manifest_gamecube_ipl_file_path.map(Path::new).into_iter()),
        repository_root,
    )
    .or_else(|| diagnostics_plan.gamecube_ipl_file_path().map(Path::to_path_buf));

    diagnostics_plan.with_restored_media_file_paths(restored_disc_file_path, restored_gamecube_ipl_file_path)
}

fn restore_gc_wii_diagnostics_directory_path(
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    diagnostics_directory_path: &Path,
) -> AppDesktopGcWiiDiscDiagnosticsPlan {
    if diagnostics_directory_path != diagnostics_plan.diagnostics_directory_path() {
        diagnostics_plan.with_restored_diagnostics_directory_path(diagnostics_directory_path.to_path_buf())
    } else {
        diagnostics_plan
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::super::test_support::{
        create_temporary_diagnostics_directory, create_temporary_repository_layout, write_diagnostics_bundle, write_diagnostics_bundle_with_manifest_and_ipl,
    };
    use super::restore_gc_wii_disc_diagnostics_result_from_plan_and_output;
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output_reloads_the_bundle_from_disk() {
        let temporary_directory = create_temporary_diagnostics_directory("restore-native-main-window-result");
        let diagnostics_directory_path = temporary_directory.join("captures");
        write_diagnostics_bundle(&diagnostics_directory_path, "Wii", "RMGE01", "Mario Galaxy");
        let diagnostics_plan = AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
            .with_diagnostics_directory_path(diagnostics_directory_path.clone())
            .with_main_dol_instruction_count(18);
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(Path::new("C:/Projects/Dolrus/dolrus"), &diagnostics_plan).unwrap();

        let diagnostics_result = restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_summary.console_name(), "Wii");
        assert_eq!(diagnostics_result.diagnostics_summary.disc_id(), "RMGE01");
        assert_eq!(diagnostics_result.diagnostics_summary.game_title(), "Mario Galaxy");
        assert!(
            diagnostics_result
                .formatted_output
                .contains("copy-ready-command label=headless-launch")
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output_recovers_from_a_drifted_default_bundle_path() {
        let temporary_repository_root = create_temporary_repository_layout("restore-drifted-default-bundle");
        let working_directory = temporary_repository_root.join("dolrus");
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        write_diagnostics_bundle_with_manifest_and_ipl(
            &diagnostics_directory_path,
            "X:/old-root/discs/Mario Galaxy.iso",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics",
            None,
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_plan = AppDesktopGcWiiDiscDiagnosticsOptions::new(temporary_repository_root.join("discs").join("Mario Galaxy.iso"))
            .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
            .with_main_dol_instruction_count(18);
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(&working_directory, &diagnostics_plan).unwrap();

        let diagnostics_result = restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
            &working_directory,
            diagnostics_plan,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_summary.console_name(), "Wii");
        assert_eq!(
            diagnostics_result.diagnostics_plan.diagnostics_directory_path(),
            diagnostics_directory_path.as_path()
        );
        assert_eq!(
            diagnostics_result
                .diagnostics_manifest
                .diagnostics_directory_path(),
            diagnostics_directory_path.as_path()
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains(&format!("diagnostics-directory path={}", diagnostics_directory_path.display()))
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output_recovers_drifted_media_paths_from_the_current_repo_root() {
        let temporary_repository_root = create_temporary_repository_layout("restore-drifted-media-paths");
        let working_directory = temporary_repository_root.join("dolrus");
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
        let recovered_gamecube_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
        fs::create_dir_all(recovered_gamecube_ipl_file_path.parent().unwrap()).unwrap();
        fs::write(&recovered_gamecube_ipl_file_path, [0x11; 32]).unwrap();
        write_diagnostics_bundle_with_manifest_and_ipl(
            &diagnostics_directory_path,
            "X:/old-root/discs/Mario Galaxy.iso",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics",
            Some("X:/old-root/bios/gc-ipl.bin"),
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_plan = AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("X:/old-root/discs/Mario Galaxy.iso"))
            .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
            .with_gamecube_ipl_file_path(PathBuf::from("X:/old-root/bios/gc-ipl.bin"))
            .with_main_dol_instruction_count(18);
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(&working_directory, &diagnostics_plan).unwrap();

        let diagnostics_result = restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
            &working_directory,
            diagnostics_plan,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_plan.disc_file_path(), recovered_disc_file_path.as_path());
        assert_eq!(
            diagnostics_result.diagnostics_plan.gamecube_ipl_file_path(),
            Some(recovered_gamecube_ipl_file_path.as_path())
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains(&format!("disc path={}", recovered_disc_file_path.display()))
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains(&recovered_gamecube_ipl_file_path.display().to_string())
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }
}
