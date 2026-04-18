use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_frame_output_formatter::format_completed_frame_publication_batch_lines;
use crate::headless_gba_linked_session_input_output_formatter::format_applied_input_update_line;
use crate::headless_gba_linked_session_joybus_output_formatter::{
    format_applied_joybus_host_transfer_update_batch_lines, format_applied_joybus_mode_update_batch_lines, format_applied_joybus_packet_update_batch_lines,
    format_blocked_joybus_host_work_batch_lines, format_serviced_joybus_command_batch_lines, format_waited_joybus_host_work_line,
};
use crate::headless_gba_linked_session_program_media_output_formatter::{
    format_applied_program_update_line, format_cartridge_save_writeback_line, format_final_machine_execution_diagnostic_lines, format_final_machine_media_line,
    format_machine_load_report_line,
};
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunOutcome;

pub(crate) fn format_detailed_report(
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    writeback_reports: &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
    include_frame_publication_lines: bool,
) -> Vec<String> {
    let mut detail_lines = Vec::new();
    let step_writeback_count = writeback_reports.partition_point(|writeback_report| writeback_report.session_step_index().is_some());
    let (mut remaining_step_writeback_reports, final_writeback_reports) = writeback_reports.split_at(step_writeback_count);

    for (console_index, machine_load_report) in run_outcome.initial_machine_load_reports() {
        detail_lines.push(format_machine_load_report_line(
            run_outcome.session_id(),
            console_index,
            machine_load_report,
            run_outcome.initial_machine_media_provenance(console_index),
            run_outcome.initial_machine_cartridge_rom_source_path(console_index),
        ));
    }

    if include_frame_publication_lines {
        for completed_frame_publication_batch_report in run_outcome.pre_run_completed_frame_publication_batch_reports() {
            detail_lines.extend(format_completed_frame_publication_batch_lines(completed_frame_publication_batch_report));
        }
    }

    for (session_step_index, session_step_view) in run_outcome.session_step_views().enumerate() {
        let (step_writeback_reports, still_remaining_step_writeback_reports) =
            split_session_step_prefix(remaining_step_writeback_reports, session_step_index, |writeback_report| {
                writeback_report.session_step_index().unwrap_or(usize::MAX)
            });
        remaining_step_writeback_reports = still_remaining_step_writeback_reports;

        detail_lines.extend(
            step_writeback_reports
                .iter()
                .map(|writeback_report| format_cartridge_save_writeback_line(run_outcome.session_id(), writeback_report)),
        );

        for applied_program_update in session_step_view.applied_program_updates() {
            detail_lines.push(format_applied_program_update_line(run_outcome.session_id(), applied_program_update));
        }

        for applied_input_update in session_step_view.applied_input_updates() {
            detail_lines.push(format_applied_input_update_line(run_outcome.session_id(), applied_input_update));
        }

        detail_lines.extend(format_applied_joybus_mode_update_batch_lines(
            run_outcome.session_id(),
            session_step_view.applied_joybus_mode_updates(),
        ));

        detail_lines.extend(format_applied_joybus_host_transfer_update_batch_lines(
            run_outcome.session_id(),
            session_step_view.applied_joybus_host_transfer_updates(),
        ));

        detail_lines.extend(format_applied_joybus_packet_update_batch_lines(
            run_outcome.session_id(),
            session_step_view.applied_joybus_packet_updates(),
        ));

        for blocked_joybus_host_work_report in session_step_view.blocked_joybus_host_work_reports() {
            detail_lines.push(format_waited_joybus_host_work_line(
                blocked_joybus_host_work_report,
                session_step_view.completed_frame_publication_count(),
                session_step_view.first_frame_index(),
                session_step_view.last_frame_index(),
            ));
            detail_lines.extend(format_blocked_joybus_host_work_batch_lines(blocked_joybus_host_work_report));
            detail_lines.extend(format_serviced_joybus_command_batch_lines(blocked_joybus_host_work_report));
        }

        if include_frame_publication_lines {
            for completed_frame_publication_batch_report in session_step_view.completed_frame_publication_batch_reports() {
                detail_lines.extend(format_completed_frame_publication_batch_lines(completed_frame_publication_batch_report));
            }
        }
    }

    for final_machine_media_view in run_outcome.final_machine_media_views() {
        detail_lines.push(format_final_machine_media_line(run_outcome.session_id(), final_machine_media_view));
        detail_lines.extend(format_final_machine_execution_diagnostic_lines(
            run_outcome.session_id(),
            final_machine_media_view,
        ));
    }
    detail_lines.extend(
        final_writeback_reports
            .iter()
            .map(|writeback_report| format_cartridge_save_writeback_line(run_outcome.session_id(), writeback_report)),
    );

    detail_lines
}

fn split_session_step_prefix<Item>(
    items: &[Item],
    session_step_index: usize,
    step_index_for_item: impl Fn(&Item) -> usize,
) -> (&[Item], &[Item]) {
    let matching_prefix_count = items.partition_point(|item| step_index_for_item(item) == session_step_index);
    items.split_at(matching_prefix_count)
}
