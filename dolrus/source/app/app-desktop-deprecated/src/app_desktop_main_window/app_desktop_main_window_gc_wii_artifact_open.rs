use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use common_filesystem::GcWiiDiscDiagnosticsManifest;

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

pub(crate) fn gc_wii_artifact_file_path(
    diagnostics_result: &AppDesktopMainWindowGcWiiDiagnosticsResult,
    artifact_kind: AppDesktopMainWindowGcWiiArtifactKind,
) -> PathBuf {
    match artifact_kind {
        AppDesktopMainWindowGcWiiArtifactKind::Manifest => {
            GcWiiDiscDiagnosticsManifest::manifest_json_file_path(diagnostics_result.diagnostics_plan.diagnostics_directory_path())
        }
        AppDesktopMainWindowGcWiiArtifactKind::Inspection => diagnostics_result.diagnostics_manifest.inspection_json_path(),
        AppDesktopMainWindowGcWiiArtifactKind::BootState => diagnostics_result.diagnostics_manifest.boot_state_json_path(),
        AppDesktopMainWindowGcWiiArtifactKind::MainDolStep => diagnostics_result
            .diagnostics_manifest
            .main_dol_step_json_path(),
    }
}

pub(crate) fn open_gc_wii_artifact_file_with_opener<FileOpener>(
    working_directory: &Path,
    diagnostics_result: &AppDesktopMainWindowGcWiiDiagnosticsResult,
    artifact_kind: AppDesktopMainWindowGcWiiArtifactKind,
    file_opener: FileOpener,
) -> Result<PathBuf, DolrusError>
where
    FileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
{
    let artifact_file_path = gc_wii_artifact_file_path(diagnostics_result, artifact_kind);
    file_opener(working_directory, &artifact_file_path)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::app_desktop_main_window_tests::{build_test_gc_wii_diagnostics_result, create_temporary_repository_layout};
    use super::{AppDesktopMainWindowGcWiiArtifactKind, gc_wii_artifact_file_path, open_gc_wii_artifact_file_with_opener};

    #[test]
    fn gc_wii_artifact_file_path_maps_each_artifact_kind_to_the_expected_bundle_file() {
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
            .diagnostics_plan
            .diagnostics_directory_path()
            .to_path_buf();

        assert_eq!(
            gc_wii_artifact_file_path(&diagnostics_result, AppDesktopMainWindowGcWiiArtifactKind::Manifest),
            diagnostics_directory_path.join("manifest.json")
        );
        assert_eq!(
            gc_wii_artifact_file_path(&diagnostics_result, AppDesktopMainWindowGcWiiArtifactKind::Inspection),
            diagnostics_directory_path.join("inspection.json")
        );
        assert_eq!(
            gc_wii_artifact_file_path(&diagnostics_result, AppDesktopMainWindowGcWiiArtifactKind::BootState),
            diagnostics_directory_path.join("boot-state.json")
        );
        assert_eq!(
            gc_wii_artifact_file_path(&diagnostics_result, AppDesktopMainWindowGcWiiArtifactKind::MainDolStep),
            diagnostics_directory_path.join("main-dol-step.json")
        );

        std::fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn open_gc_wii_artifact_file_with_opener_forwards_the_selected_artifact_path() {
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

        let opened_file_path = open_gc_wii_artifact_file_with_opener(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_result,
            AppDesktopMainWindowGcWiiArtifactKind::Inspection,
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
}
