use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionFinalMachineMediaView;

pub(crate) fn format_final_machine_execution_diagnostic_lines(
    session_id: SessionId,
    final_machine_media_view: HeadlessGbaLinkedSessionFinalMachineMediaView<'_>,
) -> Vec<String> {
    let Some(execution_diagnostic_report) = final_machine_media_view.machine_execution_diagnostic_report() else {
        return Vec::new();
    };

    let mut diagnostic_lines = Vec::new();
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.register_snapshot_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.current_fetch_window_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_data_load_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_data_store_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_general_register_write_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.current_stack_window_producer_instruction_windows_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_control_transfer_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_control_transfer_target_windows_report(),
    );
    diagnostic_lines
}

fn append_prefixed_execution_diagnostic_lines(
    diagnostic_lines: &mut Vec<String>,
    session_id: SessionId,
    console_index: usize,
    diagnostic_report: &str,
) {
    diagnostic_lines.extend(
        diagnostic_report
            .lines()
            .map(|diagnostic_line| format!("execution-diag session={} console={} {}", session_id.0, console_index, diagnostic_line)),
    );
}
