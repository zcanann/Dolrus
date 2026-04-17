use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use super::app_desktop_main_window_gc_wii_diagnostics_execution::AppDesktopMainWindowGcWiiDiagnosticsResult;
use crate::app_desktop_gc_wii_path_recovery::{normalize_gc_wii_directory_path, normalize_gc_wii_file_path};
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppDesktopMainWindowGcWiiArtifactKind {
    Manifest,
    Inspection,
    BootState,
    MainDolStep,
}

impl AppDesktopMainWindowGcWiiArtifactKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Manifest => "manifest",
            Self::Inspection => "inspection artifact",
            Self::BootState => "boot-state artifact",
            Self::MainDolStep => "main-DOL-step artifact",
        }
    }

    pub(crate) fn button_label(self) -> &'static str {
        match self {
            Self::Manifest => "Manifest",
            Self::Inspection => "Inspection",
            Self::BootState => "Boot State",
            Self::MainDolStep => "Main DOL",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppDesktopMainWindowGcWiiOpenTarget {
    DiagnosticsDirectory,
    Artifact(AppDesktopMainWindowGcWiiArtifactKind),
}

impl AppDesktopMainWindowGcWiiOpenTarget {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::DiagnosticsDirectory => "directory",
            Self::Artifact(artifact_kind) => artifact_kind.label(),
        }
    }
}

pub(crate) fn gc_wii_open_target_path(
    working_directory: &Path,
    diagnostics_result: &AppDesktopMainWindowGcWiiDiagnosticsResult,
    open_target: AppDesktopMainWindowGcWiiOpenTarget,
) -> PathBuf {
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());

    match open_target {
        AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory => normalize_gc_wii_directory_path(
            diagnostics_result
                .diagnostics_manifest
                .diagnostics_directory_path(),
            repository_root.as_deref(),
        ),
        AppDesktopMainWindowGcWiiOpenTarget::Artifact(artifact_kind) => match artifact_kind {
            AppDesktopMainWindowGcWiiArtifactKind::Manifest => {
                normalize_gc_wii_file_path(&diagnostics_result.diagnostics_manifest.manifest_json_path(), repository_root.as_deref())
            }
            AppDesktopMainWindowGcWiiArtifactKind::Inspection => {
                normalize_gc_wii_file_path(&diagnostics_result.diagnostics_manifest.inspection_json_path(), repository_root.as_deref())
            }
            AppDesktopMainWindowGcWiiArtifactKind::BootState => {
                normalize_gc_wii_file_path(&diagnostics_result.diagnostics_manifest.boot_state_json_path(), repository_root.as_deref())
            }
            AppDesktopMainWindowGcWiiArtifactKind::MainDolStep => normalize_gc_wii_file_path(
                &diagnostics_result
                    .diagnostics_manifest
                    .main_dol_step_json_path(),
                repository_root.as_deref(),
            ),
        },
    }
}

pub(crate) fn open_gc_wii_target_with_opener<PathOpener>(
    working_directory: &Path,
    diagnostics_result: &AppDesktopMainWindowGcWiiDiagnosticsResult,
    open_target: AppDesktopMainWindowGcWiiOpenTarget,
    path_opener: PathOpener,
) -> Result<PathBuf, DolrusError>
where
    PathOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let target_path = gc_wii_open_target_path(working_directory, diagnostics_result, open_target);
    path_opener(working_directory, &target_path)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::app_desktop_main_window_tests::{build_test_gc_wii_diagnostics_result, create_temporary_repository_layout};
    use super::{AppDesktopMainWindowGcWiiArtifactKind, AppDesktopMainWindowGcWiiOpenTarget, gc_wii_open_target_path, open_gc_wii_target_with_opener};

    #[test]
    fn gc_wii_open_target_path_maps_directory_and_artifact_targets_to_bundle_paths() {
        let temporary_repository_root = create_temporary_repository_layout("gc-wii-artifact-paths");
        let working_directory = temporary_repository_root.join("dolrus");
        let diagnostics_result = build_test_gc_wii_diagnostics_result(
            &temporary_repository_root,
            "artifact-paths",
            PathBuf::from("C:/roms/Mario Galaxy.iso"),
            None,
            "C:/captures/gc-wii-artifact-paths",
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("gc-wii-artifact-paths");

        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory,
            ),
            diagnostics_directory_path
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Manifest),
            ),
            diagnostics_directory_path.join("manifest.json")
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Inspection),
            ),
            diagnostics_directory_path.join("inspection.json")
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::BootState),
            ),
            diagnostics_directory_path.join("boot-state.json")
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::MainDolStep),
            ),
            diagnostics_directory_path.join("main-dol-step.json")
        );

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn gc_wii_open_target_path_recovers_stale_repo_relative_bundle_paths() {
        let temporary_repository_root = create_temporary_repository_layout("gc-wii-artifact-stale-paths");
        let working_directory = temporary_repository_root.join("dolrus");
        let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
            &temporary_repository_root,
            "artifact-stale-paths",
            PathBuf::from("C:/roms/Mario Galaxy.iso"),
            None,
            "C:/captures/gc-wii-artifact-stale-paths",
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("gc-wii-artifact-stale-paths");
        diagnostics_result
            .diagnostics_manifest
            .diagnostics_directory_path = "X:/old-root/captures/gc-wii-artifact-stale-paths".to_owned();
        diagnostics_result
            .diagnostics_manifest
            .inspection_json_file_path = "X:/old-root/captures/gc-wii-artifact-stale-paths/inspection.json".to_owned();
        diagnostics_result
            .diagnostics_manifest
            .boot_state_json_file_path = "X:/old-root/captures/gc-wii-artifact-stale-paths/boot-state.json".to_owned();
        diagnostics_result
            .diagnostics_manifest
            .main_dol_step_json_file_path = "X:/old-root/captures/gc-wii-artifact-stale-paths/main-dol-step.json".to_owned();

        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory,
            ),
            diagnostics_directory_path
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Manifest),
            ),
            diagnostics_directory_path.join("manifest.json")
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Inspection),
            ),
            diagnostics_directory_path.join("inspection.json")
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::BootState),
            ),
            diagnostics_directory_path.join("boot-state.json")
        );
        assert_eq!(
            gc_wii_open_target_path(
                working_directory.as_path(),
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::MainDolStep),
            ),
            diagnostics_directory_path.join("main-dol-step.json")
        );

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn open_gc_wii_target_with_opener_forwards_the_selected_artifact_path() {
        let temporary_repository_root = create_temporary_repository_layout("gc-wii-artifact-open");
        let diagnostics_result = build_test_gc_wii_diagnostics_result(
            &temporary_repository_root,
            "artifact-open",
            PathBuf::from("C:/roms/Mario Galaxy.iso"),
            None,
            "C:/captures/gc-wii-artifact-open",
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );

        let opened_file_path = open_gc_wii_target_with_opener(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_result,
            AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Inspection),
            |working_directory, file_path| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(
                    file_path,
                    diagnostics_result
                        .diagnostics_manifest
                        .inspection_json_path()
                        .as_path()
                );
                Ok(file_path.to_path_buf())
            },
        )
        .unwrap();

        assert_eq!(opened_file_path, diagnostics_result.diagnostics_manifest.inspection_json_path());

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn open_gc_wii_target_with_opener_forwards_the_bundle_directory_path() {
        let temporary_repository_root = create_temporary_repository_layout("gc-wii-diagnostics-directory-open");
        let diagnostics_result = build_test_gc_wii_diagnostics_result(
            &temporary_repository_root,
            "diagnostics-directory-open",
            PathBuf::from("C:/roms/Mario Galaxy.iso"),
            None,
            "C:/captures/gc-wii-diagnostics-directory-open",
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );

        let opened_directory_path = open_gc_wii_target_with_opener(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_result,
            AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory,
            |working_directory, directory_path| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(
                    directory_path,
                    diagnostics_result
                        .diagnostics_manifest
                        .diagnostics_directory_path()
                );
                Ok(directory_path.to_path_buf())
            },
        )
        .unwrap();

        assert_eq!(
            opened_directory_path,
            diagnostics_result
                .diagnostics_manifest
                .diagnostics_directory_path()
        );

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn open_gc_wii_target_with_opener_recovers_stale_manifest_paths_before_opening() {
        let temporary_repository_root = create_temporary_repository_layout("gc-wii-artifact-open-stale-paths");
        let expected_working_directory = temporary_repository_root.join("dolrus");
        let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
            &temporary_repository_root,
            "artifact-open-stale-paths",
            PathBuf::from("C:/roms/Mario Galaxy.iso"),
            None,
            "C:/captures/gc-wii-artifact-open-stale-paths",
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("gc-wii-artifact-open-stale-paths");
        diagnostics_result
            .diagnostics_manifest
            .diagnostics_directory_path = "X:/old-root/captures/gc-wii-artifact-open-stale-paths".to_owned();
        diagnostics_result
            .diagnostics_manifest
            .inspection_json_file_path = "X:/old-root/captures/gc-wii-artifact-open-stale-paths/inspection.json".to_owned();

        let opened_file_path = open_gc_wii_target_with_opener(
            expected_working_directory.as_path(),
            &diagnostics_result,
            AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Inspection),
            |working_directory, file_path| {
                assert_eq!(working_directory, expected_working_directory.as_path());
                assert_eq!(file_path, diagnostics_directory_path.join("inspection.json").as_path());
                Ok(file_path.to_path_buf())
            },
        )
        .unwrap();

        assert_eq!(opened_file_path, diagnostics_directory_path.join("inspection.json"));

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }
}
