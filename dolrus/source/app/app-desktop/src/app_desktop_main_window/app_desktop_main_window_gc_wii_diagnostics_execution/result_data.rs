use common_filesystem::GcWiiDiscDiagnosticsManifest;

use crate::{AppDesktopGcWiiDiscDiagnosticsPlan, AppDesktopGcWiiDiscDiagnosticsSummary};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowGcWiiDiagnosticsResult {
    pub(crate) diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    pub(crate) diagnostics_manifest: GcWiiDiscDiagnosticsManifest,
    pub(crate) diagnostics_summary: AppDesktopGcWiiDiscDiagnosticsSummary,
    pub(crate) headless_output: String,
    pub(crate) formatted_output: String,
}
