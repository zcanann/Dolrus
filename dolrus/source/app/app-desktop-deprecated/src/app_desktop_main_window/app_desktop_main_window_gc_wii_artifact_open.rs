use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use super::app_desktop_main_window_gc_wii_diagnostics_execution::AppDesktopMainWindowGcWiiDiagnosticsResult;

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
    diagnostics_result: &AppDesktopMainWindowGcWiiDiagnosticsResult,
    open_target: AppDesktopMainWindowGcWiiOpenTarget,
) -> PathBuf {
    match open_target {
        AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory => diagnostics_result
            .diagnostics_manifest
            .diagnostics_directory_path()
            .to_path_buf(),
        AppDesktopMainWindowGcWiiOpenTarget::Artifact(artifact_kind) => match artifact_kind {
            AppDesktopMainWindowGcWiiArtifactKind::Manifest => diagnostics_result.diagnostics_manifest.manifest_json_path(),
            AppDesktopMainWindowGcWiiArtifactKind::Inspection => diagnostics_result.diagnostics_manifest.inspection_json_path(),
            AppDesktopMainWindowGcWiiArtifactKind::BootState => diagnostics_result.diagnostics_manifest.boot_state_json_path(),
            AppDesktopMainWindowGcWiiArtifactKind::MainDolStep => diagnostics_result
                .diagnostics_manifest
                .main_dol_step_json_path(),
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
    let target_path = gc_wii_open_target_path(diagnostics_result, open_target);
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
        let diagnostics_directory_path = diagnostics_result
            .diagnostics_manifest
            .diagnostics_directory_path()
            .to_path_buf();

        assert_eq!(
            gc_wii_open_target_path(&diagnostics_result, AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory),
            diagnostics_directory_path
        );
        assert_eq!(
            gc_wii_open_target_path(
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Manifest),
            ),
            diagnostics_result.diagnostics_manifest.manifest_json_path()
        );
        assert_eq!(
            gc_wii_open_target_path(
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Inspection),
            ),
            diagnostics_result.diagnostics_manifest.inspection_json_path()
        );
        assert_eq!(
            gc_wii_open_target_path(
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::BootState),
            ),
            diagnostics_result.diagnostics_manifest.boot_state_json_path()
        );
        assert_eq!(
            gc_wii_open_target_path(
                &diagnostics_result,
                AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::MainDolStep),
            ),
            diagnostics_result
                .diagnostics_manifest
                .main_dol_step_json_path()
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
}
