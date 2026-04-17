mod execution_formatter;
mod summary_data;
mod summary_loader;
#[cfg(test)]
mod test_support;

pub use execution_formatter::format_gc_wii_disc_diagnostics_execution;
pub use summary_data::AppDesktopGcWiiDiscDiagnosticsSummary;
pub use summary_loader::load_gc_wii_disc_diagnostics_summary;
