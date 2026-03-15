use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::ConsoleKind;

use crate::headless_app_command::HeadlessAppOutputDetail;
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionServicedJoybusCommand;
use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunMode, HeadlessGbaLinkedSessionRunOutcome};

const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;
const GBA_VISIBLE_SCANLINE_COUNT: u16 = 160;

pub fn format_gba_linked_session_run_output(
    run_mode: HeadlessGbaLinkedSessionRunMode,
    output_detail: HeadlessAppOutputDetail,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
) -> String {
    let summary_line = format_run_summary(run_mode, run_outcome);

    if output_detail == HeadlessAppOutputDetail::SummaryOnly {
        return summary_line;
    }

    let detail_lines = format_detailed_report(run_outcome);
    if detail_lines.is_empty() {
        return format!("{summary_line}\nreport-detail none");
    }

    format!("{summary_line}\n{}", detail_lines.join("\n"))
}

fn format_run_summary(
    run_mode: HeadlessGbaLinkedSessionRunMode,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
) -> String {
    let run_label = match run_mode {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount { .. } => "Dolrus headless linked-session run completed",
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { .. } => "Dolrus headless linked-session step batch completed",
    };

    format!(
        "{}. GBA consoles: {}. Published frames: {}. Serviced JoyBus commands: {}. Blocked JoyBus waits: {}. Session steps: {}. First frame index: {}. Last frame index: {}. First frame scanlines: {}.",
        run_label,
        run_outcome.attached_console_count(),
        run_outcome.completed_frame_publication_count(),
        run_outcome.serviced_joybus_command_count(),
        run_outcome.blocked_on_joybus_host_work_count(),
        run_outcome.session_step_count(),
        format_optional_u64(run_outcome.first_frame_index()),
        format_optional_u64(run_outcome.last_frame_index()),
        format_optional_u16(run_outcome.first_frame_captured_scanline_count()),
    )
}

fn format_detailed_report(run_outcome: &HeadlessGbaLinkedSessionRunOutcome) -> Vec<String> {
    let mut detail_lines = Vec::new();

    for completed_frame_publication in run_outcome.completed_frame_publications() {
        detail_lines.push(format_completed_frame_publication_line(completed_frame_publication));
    }
    for serviced_joybus_command in run_outcome.serviced_joybus_commands() {
        detail_lines.push(format_serviced_joybus_command_line(serviced_joybus_command));
    }

    detail_lines
}

fn format_completed_frame_publication_line(completed_frame_publication: &GbaLinkedSessionCompletedFramePublication) -> String {
    let console_handle = completed_frame_publication.console_handle();
    let completed_frame = completed_frame_publication.completed_frame();
    let visible_frame = completed_frame.visible_frame();

    format!(
        "frame-publication session={} console={} kind={} handoffs={} frame={} scanlines={} digest=0x{:016X}",
        console_handle.session_id.0,
        completed_frame_publication.console_index(),
        format_console_kind(console_handle.console_kind),
        completed_frame_publication.completed_frame_handoff_count(),
        completed_frame.frame_index().0,
        visible_frame.captured_scanline_count(),
        completed_frame_publication_digest(completed_frame_publication),
    )
}

fn format_serviced_joybus_command_line(serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand) -> String {
    let request = serviced_joybus_command.request();
    let console_handle = request.console_handle();

    format!(
        "joybus-command session={} console={} kind={} command={} response={}",
        console_handle.session_id.0,
        request.console_index(),
        format_console_kind(console_handle.console_kind),
        format_joybus_command(request.game_boy_player_joybus_command()),
        format_joybus_response(*serviced_joybus_command.response()),
    )
}

fn format_console_kind(console_kind: ConsoleKind) -> &'static str {
    match console_kind {
        ConsoleKind::GameCube => "GameCube",
        ConsoleKind::Wii => "Wii",
        ConsoleKind::GameBoyAdvance => "GameBoyAdvance",
    }
}

fn format_joybus_command(command: GbaGameBoyPlayerJoybusCommand) -> String {
    match command {
        GbaGameBoyPlayerJoybusCommand::Poll => "Poll".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Reset => "Reset".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Receive { received_data } => {
            format!("Receive(0x{received_data:08X})")
        }
        GbaGameBoyPlayerJoybusCommand::Transfer => "Transfer".to_owned(),
    }
}

fn format_joybus_response(response: GbaGameBoyPlayerJoybusResponse) -> String {
    match response {
        GbaGameBoyPlayerJoybusResponse::Status { status } => {
            format!("Status(0x{status:02X})")
        }
        GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status } => {
            format!("ReceiveStatus(0x{status:02X})")
        }
        GbaGameBoyPlayerJoybusResponse::TransferData { transmit_data, status } => format!("TransferData(0x{transmit_data:08X},0x{status:02X})"),
    }
}

fn format_optional_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn format_optional_u16(value: Option<u16>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

// Use a lightweight stable digest so owners can diff frame output without dumping all pixels.
fn completed_frame_publication_digest(completed_frame_publication: &GbaLinkedSessionCompletedFramePublication) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;
    let visible_frame = completed_frame_publication.completed_frame().visible_frame();

    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT {
        let scanline_captured = if visible_frame.scanline_captured(scanline) { 1 } else { 0 };
        digest = digest_byte(digest, scanline_captured);

        let Some(scanline_colors) = visible_frame.scanline_colors(scanline) else {
            continue;
        };

        for color in scanline_colors.iter() {
            for color_byte in color.raw_value().to_le_bytes() {
                digest = digest_byte(digest, color_byte);
            }
        }
    }

    digest
}

fn digest_byte(
    digest: u64,
    byte: u8,
) -> u64 {
    (digest ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

    use super::{format_gba_linked_session_run_output, format_joybus_command, format_joybus_response};
    use crate::headless_app_command::HeadlessAppOutputDetail;
    use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread};

    #[test]
    fn summary_only_output_stays_single_line() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessAppOutputDetail::SummaryOnly,
            &run_outcome,
        );

        assert!(!formatted_output.contains('\n'));
        assert!(formatted_output.contains("Blocked JoyBus waits: 0."));
    }

    #[test]
    fn detailed_output_reports_when_no_frame_or_joybus_details_exist() {
        let run_outcome =
            run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0))
                .unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_target_completed_frame_publication_count(0)
                .run_mode(),
            HeadlessAppOutputDetail::DetailedReport,
            &run_outcome,
        );

        assert!(formatted_output.ends_with("report-detail none"));
    }

    #[test]
    fn detailed_output_lists_completed_frame_publication_lines() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessAppOutputDetail::DetailedReport,
            &run_outcome,
        );

        assert!(
            formatted_output.contains("\nframe-publication session=0 console=0 kind=GameBoyAdvance handoffs=1 frame=0 scanlines=160 digest=0x9D9C62FF4FAB0445")
        );
    }

    #[test]
    fn joybus_command_and_response_formatters_are_compact_and_diffable() {
        assert_eq!(
            format_joybus_command(GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }),
            "Receive(0x11223344)"
        );
        assert_eq!(
            format_joybus_response(GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x3A }),
            "ReceiveStatus(0x3A)"
        );
    }
}
