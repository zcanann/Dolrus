use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;
use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunMode, HeadlessGbaLinkedSessionRunOutcome};

pub(crate) fn format_run_summary(
    run_mode: HeadlessGbaLinkedSessionRunMode,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    cartridge_save_writeback_count: usize,
) -> String {
    let summary_view = run_outcome.summary_view();
    let run_label = match run_mode {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount { .. }
        | HeadlessGbaLinkedSessionRunMode::UntilVisibleFramePublicationCount { .. } => "Dolrus headless linked-session run completed",
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { .. } => "Dolrus headless linked-session step batch completed",
        HeadlessGbaLinkedSessionRunMode::UntilPendingJoybusHostWorkBatchCount { .. } => "Dolrus headless linked-session JoyBus host-work wait completed",
    };
    let completion_target_reached = summary_view.termination() != HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached;

    format!(
        "{}. Completion target reached: {}. GBA consoles: {}. Program load reports: {}. Applied program updates: {}. Applied input updates: {}. Applied JoyBus mode updates: {}. Applied JoyBus host transfer updates: {}. Applied JoyBus packet updates: {}. Published frames: {}. Serviced JoyBus commands: {}. Blocked JoyBus waits: {}. Session steps: {}. First frame index: {}. Last frame index: {}. First frame scanlines: {}. Cartridge save write-backs: {}.",
        run_label,
        if completion_target_reached { "yes" } else { "no" },
        summary_view.attached_console_count(),
        summary_view.program_load_report_count(),
        summary_view.applied_program_update_count(),
        summary_view.applied_input_update_count(),
        summary_view.applied_joybus_mode_update_count(),
        summary_view.applied_joybus_host_transfer_update_count(),
        summary_view.applied_joybus_packet_update_count(),
        summary_view.completed_frame_publication_count(),
        summary_view.serviced_joybus_command_count(),
        summary_view.blocked_joybus_wait_count(),
        summary_view.session_step_count(),
        format_optional_u64(summary_view.first_frame_index()),
        format_optional_u64(summary_view.last_frame_index()),
        format_optional_u16(summary_view.first_frame_captured_scanline_count()),
        cartridge_save_writeback_count,
    )
}

fn format_optional_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn format_optional_u16(value: Option<u16>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}
