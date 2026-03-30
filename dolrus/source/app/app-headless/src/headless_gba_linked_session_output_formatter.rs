use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::{GbaCartridgeLoadMetadata, GbaFirmwareLoadMetadata, GbaProgramLoadReport};
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::{ConsoleKind, SessionId};

use crate::headless_app_command::HeadlessAppOutputDetail;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport,
    HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport, HeadlessGbaLinkedSessionServicedJoybusCommand,
};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionAppliedJoybusModeUpdate,
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate,
    HeadlessGbaLinkedSessionAppliedProgramUpdate, HeadlessGbaLinkedSessionDetailedReportEntryView, HeadlessGbaLinkedSessionFinalMachineMediaView,
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionRunMode, HeadlessGbaLinkedSessionRunOutcome,
};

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
        "{}. GBA consoles: {}. Program load reports: {}. Applied program updates: {}. Applied input updates: {}. Applied JoyBus packet updates: {}. Published frames: {}. Serviced JoyBus commands: {}. Blocked JoyBus waits: {}. Session steps: {}. First frame index: {}. Last frame index: {}. First frame scanlines: {}.",
        run_label,
        run_outcome.attached_console_count(),
        run_outcome.initial_machine_load_report_count(),
        run_outcome.applied_program_update_count(),
        run_outcome.applied_input_update_count(),
        run_outcome.applied_joybus_packet_update_count(),
        run_outcome.completed_frame_publication_count(),
        run_outcome
            .blocked_joybus_host_work_reports()
            .iter()
            .map(|blocked_joybus_host_work_report| blocked_joybus_host_work_report.serviced_joybus_commands().len())
            .sum::<usize>(),
        run_outcome.blocked_joybus_host_work_reports().len(),
        run_outcome.session_step_count(),
        format_optional_u64(run_outcome.first_frame_index()),
        format_optional_u64(run_outcome.last_frame_index()),
        format_optional_u16(run_outcome.first_frame_captured_scanline_count()),
    )
}

fn format_detailed_report(run_outcome: &HeadlessGbaLinkedSessionRunOutcome) -> Vec<String> {
    let mut detail_lines = Vec::new();

    for detailed_report_entry_view in run_outcome.detailed_report_entry_views() {
        match detailed_report_entry_view {
            HeadlessGbaLinkedSessionDetailedReportEntryView::MachineLoadReport {
                console_index,
                machine_load_report,
                machine_media_provenance,
                cartridge_rom_source_path,
            } => detail_lines.push(format_machine_load_report_line(
                run_outcome.session_id(),
                console_index,
                machine_load_report,
                machine_media_provenance,
                cartridge_rom_source_path,
            )),
            HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedProgramUpdate(applied_program_update) => {
                detail_lines.push(format_applied_program_update_line(run_outcome.session_id(), applied_program_update))
            }
            HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedInputUpdate(applied_input_update) => {
                detail_lines.push(format_applied_input_update_line(run_outcome.session_id(), applied_input_update))
            }
            HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusModeUpdate(applied_joybus_mode_update) => {
                detail_lines.push(format_applied_joybus_mode_update_line(run_outcome.session_id(), applied_joybus_mode_update))
            }
            HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusHostTransferUpdate(applied_joybus_host_transfer_update) => detail_lines.push(
                format_applied_joybus_host_transfer_update_line(run_outcome.session_id(), applied_joybus_host_transfer_update),
            ),
            HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusPacketUpdate(applied_joybus_packet_update) => {
                detail_lines.push(format_applied_joybus_packet_update_line(run_outcome.session_id(), applied_joybus_packet_update))
            }
            HeadlessGbaLinkedSessionDetailedReportEntryView::BlockedJoybusHostWorkReport(blocked_joybus_host_work_report) => {
                detail_lines.extend(format_blocked_joybus_host_work_lines(blocked_joybus_host_work_report));
                detail_lines.extend(format_serviced_joybus_command_lines(blocked_joybus_host_work_report));
            }
            HeadlessGbaLinkedSessionDetailedReportEntryView::CompletedFramePublicationBatchReport(completed_frame_publication_batch_report) => {
                detail_lines.extend(format_completed_frame_publication_lines(completed_frame_publication_batch_report));
            }
        }
    }

    detail_lines.extend(
        run_outcome
            .final_machine_media_views()
            .into_iter()
            .map(|final_machine_media_view| format_final_machine_media_line(run_outcome.session_id(), final_machine_media_view)),
    );

    detail_lines
}

fn format_applied_input_update_line(
    session_id: SessionId,
    applied_input_update: &HeadlessGbaLinkedSessionAppliedInputUpdate,
) -> String {
    format!(
        "input-update session={} step={} console={} kind=GameBoyAdvance pressed-keys=0x{:04X} keypad-irq-requested={}",
        session_id.0,
        applied_input_update.session_step_index(),
        applied_input_update.console_index(),
        applied_input_update.pressed_keys_mask(),
        applied_input_update.keypad_irq_requested(),
    )
}

fn format_applied_program_update_line(
    session_id: SessionId,
    applied_program_update: &HeadlessGbaLinkedSessionAppliedProgramUpdate,
) -> String {
    match applied_program_update {
        HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(applied_program_load_update) => {
            format_applied_program_load_update_line(session_id, applied_program_load_update)
        }
        HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(applied_program_clear_update) => {
            format_applied_program_clear_update_line(session_id, applied_program_clear_update)
        }
    }
}

fn format_machine_load_report_line(
    session_id: SessionId,
    console_index: usize,
    machine_load_report: &GbaProgramLoadReport,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
    cartridge_rom_source_path: Option<&str>,
) -> String {
    format!(
        "load-report session={} console={} kind=GameBoyAdvance {} {} {}",
        session_id.0,
        console_index,
        format_program_load_report_fields(machine_load_report),
        format_optional_program_media_provenance_field(machine_media_provenance),
        format_optional_cartridge_rom_source_path_field(cartridge_rom_source_path),
    )
}

fn format_final_machine_media_line(
    session_id: SessionId,
    final_machine_media_view: HeadlessGbaLinkedSessionFinalMachineMediaView<'_>,
) -> String {
    format!(
        "final-media session={} console={} kind=GameBoyAdvance {} {} {}",
        session_id.0,
        final_machine_media_view.console_index(),
        format_optional_program_load_report_fields(final_machine_media_view.machine_load_report()),
        format_optional_program_media_provenance_field(final_machine_media_view.machine_media_provenance()),
        format_optional_cartridge_rom_source_path_field(final_machine_media_view.cartridge_rom_source_path()),
    )
}

fn format_applied_program_load_update_line(
    session_id: SessionId,
    applied_program_load_update: &HeadlessGbaLinkedSessionAppliedProgramLoadUpdate,
) -> String {
    format!(
        "program-update session={} step={} console={} kind=GameBoyAdvance action=load {} {} {}",
        session_id.0,
        applied_program_load_update.session_step_index(),
        applied_program_load_update.console_index(),
        format_program_load_report_fields(applied_program_load_update.machine_load_report()),
        format_optional_program_media_provenance_field(Some(applied_program_load_update.machine_media_provenance())),
        format_optional_cartridge_rom_source_path_field(applied_program_load_update.cartridge_rom_source_path()),
    )
}

fn format_applied_program_clear_update_line(
    session_id: SessionId,
    applied_program_clear_update: &HeadlessGbaLinkedSessionAppliedProgramClearUpdate,
) -> String {
    format!(
        "program-update session={} step={} console={} kind=GameBoyAdvance action=clear",
        session_id.0,
        applied_program_clear_update.session_step_index(),
        applied_program_clear_update.console_index(),
    )
}

fn format_program_load_report_fields(machine_load_report: &GbaProgramLoadReport) -> String {
    format!(
        "boot={} firmware={} cartridge={}",
        format!("{:?}", machine_load_report.boot_path()),
        format_firmware_metadata(machine_load_report.firmware_metadata()),
        format_cartridge_metadata(machine_load_report.cartridge_metadata()),
    )
}

fn format_optional_program_load_report_fields(machine_load_report: Option<&GbaProgramLoadReport>) -> String {
    machine_load_report.map_or_else(|| "boot=none firmware=none cartridge=none".to_owned(), format_program_load_report_fields)
}

fn format_optional_program_media_provenance_field(machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>) -> String {
    format!(
        "source={}",
        machine_media_provenance.map_or("none", HeadlessGbaLinkedSessionProgramMediaProvenance::output_label)
    )
}

fn format_optional_cartridge_rom_source_path_field(cartridge_rom_source_path: Option<&str>) -> String {
    match cartridge_rom_source_path {
        Some(cartridge_rom_source_path) => format!("cartridge-source-path={cartridge_rom_source_path:?}"),
        None => "cartridge-source-path=none".to_owned(),
    }
}

fn format_applied_joybus_mode_update_line(
    session_id: SessionId,
    applied_joybus_mode_update: &HeadlessGbaLinkedSessionAppliedJoybusModeUpdate,
) -> String {
    match applied_joybus_mode_update {
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::GameBoyPlayer(applied_joybus_mode_update) => {
            format_game_boy_player_applied_joybus_mode_update_line(session_id, applied_joybus_mode_update)
        }
    }
}

fn format_applied_joybus_host_transfer_update_line(
    session_id: SessionId,
    applied_joybus_host_transfer_update: &HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate,
) -> String {
    match applied_joybus_host_transfer_update {
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::GameBoyPlayer(applied_joybus_host_transfer_update) => {
            format_game_boy_player_applied_joybus_host_transfer_update_line(session_id, applied_joybus_host_transfer_update)
        }
    }
}

fn format_game_boy_player_applied_joybus_mode_update_line(
    session_id: SessionId,
    applied_joybus_mode_update: &HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
) -> String {
    format!(
        "joybus-mode-update session={} step={} console={} kind=GameBoyAdvance control=0x{:04X} status=0x{:04X}",
        session_id.0,
        applied_joybus_mode_update.session_step_index(),
        applied_joybus_mode_update.console_index(),
        applied_joybus_mode_update.joybus_control(),
        applied_joybus_mode_update.joybus_status(),
    )
}

fn format_game_boy_player_applied_joybus_host_transfer_update_line(
    session_id: SessionId,
    applied_joybus_host_transfer_update: &HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
) -> String {
    format!(
        "joybus-host-transfer-update session={} step={} console={} kind=GameBoyAdvance control=0x{:04X} status=0x{:04X} transmit=0x{:08X}",
        session_id.0,
        applied_joybus_host_transfer_update.session_step_index(),
        applied_joybus_host_transfer_update.console_index(),
        applied_joybus_host_transfer_update.joybus_control(),
        applied_joybus_host_transfer_update.joybus_status(),
        applied_joybus_host_transfer_update.joybus_transmit_data(),
    )
}

fn format_applied_joybus_packet_update_line(
    session_id: SessionId,
    applied_joybus_packet_update: &HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate,
) -> String {
    match applied_joybus_packet_update {
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::GameBoyPlayer(applied_joybus_packet_update) => {
            format_game_boy_player_applied_joybus_packet_update_line(session_id, applied_joybus_packet_update)
        }
    }
}

fn format_game_boy_player_applied_joybus_packet_update_line(
    session_id: SessionId,
    applied_joybus_packet_update: &HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
) -> String {
    let (command_packet, command_len) = applied_joybus_packet_update.command().encode();
    let (response_packet, response_len) = applied_joybus_packet_update.response().encode();

    format!(
        "joybus-packet-update session={} step={} console={} kind=GameBoyAdvance command={} command-packet={} response={} response-packet={}",
        session_id.0,
        applied_joybus_packet_update.session_step_index(),
        applied_joybus_packet_update.console_index(),
        format_game_boy_player_joybus_command(applied_joybus_packet_update.command()),
        format_packet_bytes(&command_packet[..command_len]),
        format_game_boy_player_joybus_response(applied_joybus_packet_update.response()),
        format_packet_bytes(&response_packet[..response_len]),
    )
}

fn format_completed_frame_publication_lines(
    completed_frame_publication_batch_report: &HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport
) -> Vec<String> {
    completed_frame_publication_batch_report
        .completed_frame_publications()
        .iter()
        .map(|completed_frame_publication| {
            format_completed_frame_publication_line(completed_frame_publication_batch_report.session_step_index(), completed_frame_publication)
        })
        .collect()
}

fn format_completed_frame_publication_line(
    session_step_index: Option<usize>,
    completed_frame_publication: &GbaLinkedSessionCompletedFramePublication,
) -> String {
    let console_handle = completed_frame_publication.console_handle();
    let completed_frame = completed_frame_publication.completed_frame();
    let visible_frame = completed_frame.visible_frame();

    format!(
        "frame-publication session={} step={} console={} kind={} handoffs={} frame={} scanlines={} digest=0x{:016X}",
        console_handle.session_id.0,
        format_session_step_index(session_step_index),
        completed_frame_publication.console_index(),
        format_console_kind(console_handle.console_kind),
        completed_frame_publication.completed_frame_handoff_count(),
        completed_frame.frame_index().0,
        visible_frame.captured_scanline_count(),
        completed_frame_publication_digest(completed_frame_publication),
    )
}

fn format_serviced_joybus_command_lines(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> Vec<String> {
    blocked_joybus_host_work_report
        .serviced_joybus_commands()
        .iter()
        .map(|serviced_joybus_command| format_serviced_joybus_command_line(blocked_joybus_host_work_report.session_step_index(), serviced_joybus_command))
        .collect()
}

fn format_serviced_joybus_command_line(
    session_step_index: usize,
    serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand,
) -> String {
    match serviced_joybus_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => {
            let request = serviced_command.request();
            let console_handle = request.console_handle();

            format!(
                "joybus-command session={} step={} console={} kind={} command={} response={}",
                console_handle.session_id.0,
                session_step_index,
                request.console_index(),
                format_console_kind(console_handle.console_kind),
                format_serviced_joybus_command_command(serviced_joybus_command),
                format_serviced_joybus_command_response(serviced_joybus_command),
            )
        }
    }
}

fn format_blocked_joybus_host_work_lines(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> Vec<String> {
    blocked_joybus_host_work_report
        .pending_joybus_host_command_requests()
        .iter()
        .map(|pending_request| format_blocked_joybus_host_work_line(blocked_joybus_host_work_report.session_step_index(), pending_request))
        .collect()
}

fn format_blocked_joybus_host_work_line(
    session_step_index: usize,
    pending_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest,
) -> String {
    match pending_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => {
            let request = blocked_request.request();
            let console_handle = request.console_handle();
            let pending_command = request.pending_command();

            format!(
                "joybus-blocked session={} step={} console={} kind={} command={} control=0x{:04X} status=0x{:04X} transmit=0x{:08X}",
                console_handle.session_id.0,
                session_step_index,
                request.console_index(),
                format_console_kind(console_handle.console_kind),
                format_blocked_joybus_host_command_request_command(pending_request),
                pending_command.joybus_control(),
                pending_command.joybus_status(),
                pending_command.joybus_transmit_data(),
            )
        }
    }
}

fn format_console_kind(console_kind: ConsoleKind) -> &'static str {
    match console_kind {
        ConsoleKind::GameCube => "GameCube",
        ConsoleKind::Wii => "Wii",
        ConsoleKind::GameBoyAdvance => "GameBoyAdvance",
    }
}

fn format_firmware_metadata(firmware_metadata: Option<&GbaFirmwareLoadMetadata>) -> String {
    match firmware_metadata {
        Some(firmware_metadata) => {
            format!("{:?}(checksum=0x{:08X})", firmware_metadata.image_kind(), firmware_metadata.bios_checksum())
        }
        None => "none".to_owned(),
    }
}

fn format_cartridge_metadata(cartridge_metadata: Option<&GbaCartridgeLoadMetadata>) -> String {
    match cartridge_metadata {
        Some(cartridge_metadata) => {
            let cartridge_header = cartridge_metadata.header();
            let save_type_fragment = format_cartridge_save_type_fragment(cartridge_metadata);
            let pristine_rom_byte_fragment = format!(",pristine_rom_bytes={}", cartridge_metadata.pristine_rom_byte_count());
            format!(
                "{}(code={},maker={}{}{},visible_rom_bytes={},header_check={})",
                cartridge_header.game_title_text(),
                cartridge_header.game_code_text(),
                cartridge_header.maker_code_text(),
                save_type_fragment,
                pristine_rom_byte_fragment,
                cartridge_metadata.visible_rom_byte_count(),
                if cartridge_header.has_valid_complement_check() { "valid" } else { "invalid" }
            )
        }
        None => "none".to_owned(),
    }
}

fn format_cartridge_save_type_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    match (cartridge_metadata.provisioned_save_type(), cartridge_metadata.detected_save_type()) {
        (None, None) => String::new(),
        (Some(provisioned_save_type), Some(detected_save_type)) if provisioned_save_type == detected_save_type => format!(",save={provisioned_save_type:?}"),
        (Some(provisioned_save_type), detected_save_type) => {
            let detected_save_type_text = detected_save_type
                .map(|detected_save_type| format!("{detected_save_type:?}"))
                .unwrap_or_else(|| "none".to_owned());
            format!(",save={provisioned_save_type:?}(detected={})", detected_save_type_text)
        }
        (None, Some(detected_save_type)) => format!(",save=none(detected={detected_save_type:?})"),
    }
}

fn format_blocked_joybus_host_command_request_command(pending_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> String {
    match pending_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => {
            format_game_boy_player_joybus_command(blocked_request.request().pending_command().command())
        }
    }
}

fn format_serviced_joybus_command_command(serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand) -> String {
    match serviced_joybus_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => {
            format_game_boy_player_joybus_command(serviced_command.request().pending_command().command())
        }
    }
}

fn format_serviced_joybus_command_response(serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand) -> String {
    match serviced_joybus_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => format_game_boy_player_joybus_response(serviced_command.response()),
    }
}

fn format_game_boy_player_joybus_command(command: GbaGameBoyPlayerJoybusCommand) -> String {
    match command {
        GbaGameBoyPlayerJoybusCommand::Poll => "Poll".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Reset => "Reset".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Receive { received_data } => {
            format!("Receive(0x{received_data:08X})")
        }
        GbaGameBoyPlayerJoybusCommand::Transfer => "Transfer".to_owned(),
    }
}

fn format_game_boy_player_joybus_response(response: GbaGameBoyPlayerJoybusResponse) -> String {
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

fn format_session_step_index(session_step_index: Option<usize>) -> String {
    session_step_index.map_or_else(|| "pre-run".to_owned(), |session_step_index| session_step_index.to_string())
}

fn format_packet_bytes(packet_bytes: &[u8]) -> String {
    let mut encoded_packet = String::from("0x");

    for packet_byte in packet_bytes {
        encoded_packet.push_str(&format!("{packet_byte:02X}"));
    }

    encoded_packet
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
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_errors::DolrusError;
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_session_types::SessionId;

    use super::{format_game_boy_player_joybus_command, format_game_boy_player_joybus_response, format_gba_linked_session_run_output};
    use crate::headless_app_command::HeadlessAppOutputDetail;
    use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
    use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
    use crate::headless_gba_linked_session_joybus_bootstrap::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap,
    };
    use crate::headless_gba_linked_session_joybus_host_transfer_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
        HeadlessGbaLinkedSessionJoybusHostTransferStep,
    };
    use crate::headless_gba_linked_session_joybus_mode_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep,
    };
    use crate::headless_gba_linked_session_joybus_packet_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript,
    };
    use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
    use crate::headless_gba_linked_session_runner::{
        HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_driver_on_emulation_thread,
        run_gba_linked_session_driver_on_emulation_thread_with_input_script, run_gba_linked_session_on_emulation_thread,
        run_gba_linked_session_program_load_requests_on_emulation_thread, run_gba_linked_session_program_load_requests_with_owner_configuration,
        run_gba_linked_session_with_owner_configuration,
    };
    use crate::headless_gba_test_media::{build_branch_to_self_multiboot_payload, build_branch_to_self_test_bios, build_test_cartridge_rom};

    #[test]
    fn summary_only_output_stays_single_line() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessAppOutputDetail::SummaryOnly,
            &run_outcome,
        );

        assert!(!formatted_output.contains('\n'));
        assert!(formatted_output.contains("Program load reports: 0."));
        assert!(formatted_output.contains("Applied input updates: 0."));
        assert!(formatted_output.contains("Applied JoyBus packet updates: 0."));
        assert!(formatted_output.contains("Blocked JoyBus waits: 0."));
    }

    #[test]
    fn detailed_output_lists_final_media_lines_for_blank_sessions() {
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

        assert!(
            formatted_output.contains(
                "\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=none firmware=none cartridge=none source=none cartridge-source-path=none"
            )
        );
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
            formatted_output
                .contains("\nframe-publication session=0 step=0 console=0 kind=GameBoyAdvance handoffs=1 frame=0 scanlines=160 digest=0x9D9C62FF4FAB0445")
        );
    }

    #[test]
    fn detailed_output_lists_machine_load_report_lines_for_loaded_sessions() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-load-report-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(91);
                let temporary_directory = create_temporary_media_directory("output-load-report");
                let bios_file_path = temporary_directory.join("console-0-bios.bin");
                let cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let multiboot_file_path = temporary_directory.join("console-2.mb");

                fs::write(&bios_file_path, build_branch_to_self_test_bios()).unwrap();
                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3)
                    .with_target_completed_frame_publication_count(0);
                let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, bios_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(1, cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(2, multiboot_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(3)
                    .unwrap();
                let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread(configuration, owned_program_load_requests).unwrap();

                let formatted_output = format_gba_linked_session_run_output(
                    configuration.run_mode(),
                    HeadlessAppOutputDetail::DetailedReport,
                    &run_outcome,
                );

                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains("Applied input updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 0."));
                assert!(formatted_output.contains(
                    "\nload-report session=91 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("
                ));
                assert!(formatted_output.contains(
                    &format!(
                        "\nload-report session=91 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        cartridge_rom_file_path.display().to_string(),
                    )
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=91 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=owner-provided cartridge-source-path=none"
                ));
                assert!(formatted_output.contains(
                    "\nfinal-media session=91 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("
                ));
                assert!(formatted_output.contains(
                    &format!(
                        "\nfinal-media session=91 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        cartridge_rom_file_path.display().to_string(),
                    )
                ));
                assert!(formatted_output.contains(
                    "\nfinal-media session=91 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=owner-provided cartridge-source-path=none"
                ));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_lists_applied_input_update_lines() {
        let session_id = SessionId(92);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let input_script = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 0, 0x0001)
            .unwrap()
            .with_pressed_keys_step(0, 1, 0x0000)
            .unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_key_control(0x4000 | 0x0001)
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(2)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_driver_on_emulation_thread_with_input_script(configuration, driver, input_script).unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);

        assert!(formatted_output.contains("Applied input updates: 2."));
        assert!(formatted_output.contains("Applied JoyBus packet updates: 0."));
        assert!(formatted_output.contains("\ninput-update session=92 step=0 console=0 kind=GameBoyAdvance pressed-keys=0x0001 keypad-irq-requested=true"));
        assert!(formatted_output.contains("\ninput-update session=92 step=1 console=0 kind=GameBoyAdvance pressed-keys=0x0000 keypad-irq-requested=false"));
    }

    #[test]
    fn detailed_output_reports_none_for_direct_driver_cartridge_source_paths() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-driver-cartridge-source-path-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(911);
                let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                let program_load_request = GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes);
                let linked_session_driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(session_id, &[program_load_request]).unwrap();
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_completed_frame_publication_count(0);
                let run_outcome = run_gba_linked_session_driver_on_emulation_thread(configuration, linked_session_driver).unwrap();

                let formatted_output =
                    format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);

                assert!(formatted_output.contains(
                    "\nfinal-media session=911 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=driver-provided cartridge-source-path=none"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=911 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=driver-provided cartridge-source-path=none"
                ));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_lists_applied_joybus_packet_update_lines() {
        let session_id = SessionId(93);
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_joybus_mode_step(0, 0, 0x0040, 0x0000)
            .unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(game_boy_player_packet_step(
                0,
                0,
                GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
            ))
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script,
            HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script,
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);

        assert!(formatted_output.contains("Applied input updates: 0."));
        assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
        assert!(formatted_output.contains(
            "\njoybus-packet-update session=93 step=0 console=0 kind=GameBoyAdvance command=Receive(0x11223344) command-packet=0x1544332211 response=ReceiveStatus(0x02) response-packet=0x02"
        ));
    }

    #[test]
    fn detailed_output_lists_applied_joybus_mode_and_host_transfer_update_lines_before_packets() {
        let session_id = SessionId(931);
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_joybus_mode_step(0, 0, 0x0040, 0x0030)
            .unwrap();
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0040, 0x0030, 0x1122_3344)
            .unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(game_boy_player_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll))
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);
        let mode_line_index = formatted_output
            .find("\njoybus-mode-update session=931 step=0 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030")
            .unwrap();
        let host_transfer_line_index = formatted_output
            .find("\njoybus-host-transfer-update session=931 step=0 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030 transmit=0x11223344")
            .unwrap();
        let packet_line_index = formatted_output
            .find("\njoybus-packet-update session=931 step=0 console=0 kind=GameBoyAdvance command=Poll command-packet=0x00 response=Status(0x38) response-packet=0x000438")
            .unwrap();

        assert!(mode_line_index < host_transfer_line_index);
        assert!(host_transfer_line_index < packet_line_index);
    }

    #[test]
    fn detailed_output_lists_blocked_joybus_host_work_lines() {
        let session_id = SessionId(94);
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script,
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);

        assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
        assert!(
            formatted_output
                .contains("\njoybus-blocked session=94 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
        );
        assert!(
            formatted_output
                .contains("\njoybus-command session=94 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
        );
    }

    #[test]
    fn detailed_output_preserves_step_chronology_between_blocked_joybus_work_and_frame_publications() {
        let session_id = SessionId(95);
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0040, 0x0030, 0x1122_3344)
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(session_id);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script,
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);
        let blocked_line_index = formatted_output
            .find("\njoybus-blocked session=95 step=0 console=0 kind=GameBoyAdvance command=Transfer")
            .unwrap();
        let serviced_line_index = formatted_output
            .find("\njoybus-command session=95 step=0 console=0 kind=GameBoyAdvance command=Transfer")
            .unwrap();
        let frame_line_index = formatted_output
            .find("\nframe-publication session=95 step=0 console=0 kind=GameBoyAdvance")
            .unwrap();

        assert!(blocked_line_index < serviced_line_index);
        assert!(serviced_line_index < frame_line_index);
    }

    #[test]
    fn detailed_output_keeps_multi_console_blocked_joybus_batches_in_console_order() {
        let session_id = SessionId(96);
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
            .unwrap()
            .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_machine_count(2)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script,
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);
        let blocked_console_0_line_index = formatted_output
            .find("\njoybus-blocked session=96 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
            .unwrap();
        let blocked_console_1_line_index = formatted_output
            .find("\njoybus-blocked session=96 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788")
            .unwrap();
        let serviced_console_0_line_index = formatted_output
            .find("\njoybus-command session=96 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
            .unwrap();
        let serviced_console_1_line_index = formatted_output
            .find("\njoybus-command session=96 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)")
            .unwrap();

        assert!(formatted_output.contains("Serviced JoyBus commands: 2."));
        assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
        assert!(blocked_console_0_line_index < blocked_console_1_line_index);
        assert!(blocked_console_1_line_index < serviced_console_0_line_index);
        assert!(serviced_console_0_line_index < serviced_console_1_line_index);
    }

    #[test]
    fn detailed_output_keeps_multi_console_blocked_joybus_batches_ahead_of_same_step_frame_publications_for_bootstrap_runs() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-multi-console-blocked-joybus-frame-order-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(97);
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3);
                let input_script = HeadlessGbaLinkedSessionInputScript::default()
                    .with_pressed_keys_step(1, 0, 0x0001)
                    .unwrap();
                let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                    .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                    .unwrap();
                let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                    .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                    .unwrap()
                    .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                    .unwrap();
                let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_packet_step(game_boy_player_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll))
                    .unwrap();
                let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                    configuration,
                    vec![None, None, None],
                    input_script,
                    joybus_bootstrap,
                    HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    joybus_host_transfer_script,
                    joybus_packet_script,
                )
                .unwrap();
                let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);
                let blocked_console_0_line_index = formatted_output
                    .find("\njoybus-blocked session=97 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
                    .unwrap();
                let blocked_console_1_line_index = formatted_output
                    .find("\njoybus-blocked session=97 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788")
                    .unwrap();
                let serviced_console_0_line_index = formatted_output
                    .find("\njoybus-command session=97 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
                    .unwrap();
                let serviced_console_1_line_index = formatted_output
                    .find("\njoybus-command session=97 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)")
                    .unwrap();
                let first_frame_line_index = formatted_output
                    .find("\nframe-publication session=97 step=0 console=")
                    .unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied input updates: 1."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains("Serviced JoyBus commands: 2."));
                assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
                assert!(formatted_output.contains("Session steps: 1."));
                assert!(blocked_console_0_line_index < blocked_console_1_line_index);
                assert!(blocked_console_1_line_index < serviced_console_0_line_index);
                assert!(serviced_console_0_line_index < serviced_console_1_line_index);
                assert!(serviced_console_1_line_index < first_frame_line_index);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_keeps_mixed_media_blocked_joybus_batches_ahead_of_same_step_frame_publications() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-mixed-media-joybus-frame-order-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("output-mixed-media-joybus-frame-order");
                let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
                let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
                let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

                fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

                let session_id = SessionId(98);
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3);
                let input_script = HeadlessGbaLinkedSessionInputScript::default()
                    .with_pressed_keys_step(1, 0, 0x0001)
                    .unwrap();
                let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                    .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                    .unwrap();
                let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                    .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                    .unwrap()
                    .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                    .unwrap();
                let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_packet_step(game_boy_player_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll))
                    .unwrap();
                let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(3)
                    .unwrap();
                let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                    configuration,
                    owned_program_load_requests,
                    input_script,
                    joybus_bootstrap,
                    HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    joybus_host_transfer_script,
                    joybus_packet_script,
                )
                .unwrap();
                let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome);
                let load_console_0_line_index = formatted_output
                    .find("\nload-report session=98 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown(")
                    .unwrap();
                let load_console_1_line_index = formatted_output
                    .find(
                        "\nload-report session=98 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)",
                    )
                    .unwrap();
                let load_console_2_line_index = formatted_output
                    .find("\nload-report session=98 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none")
                    .unwrap();
                let input_line_index = formatted_output
                    .find("\ninput-update session=98 step=0 console=1 kind=GameBoyAdvance pressed-keys=0x0001 keypad-irq-requested=false")
                    .unwrap();
                let packet_line_index = formatted_output
                    .find("\njoybus-packet-update session=98 step=0 console=2 kind=GameBoyAdvance command=Poll command-packet=0x00 response=Status(0x30) response-packet=0x000430")
                    .unwrap();
                let blocked_console_0_line_index = formatted_output
                    .find("\njoybus-blocked session=98 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
                    .unwrap();
                let blocked_console_1_line_index = formatted_output
                    .find("\njoybus-blocked session=98 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788")
                    .unwrap();
                let serviced_console_0_line_index = formatted_output
                    .find("\njoybus-command session=98 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
                    .unwrap();
                let serviced_console_1_line_index = formatted_output
                    .find("\njoybus-command session=98 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)")
                    .unwrap();
                let first_frame_line_index = formatted_output
                    .find("\nframe-publication session=98 step=0 console=")
                    .unwrap();

                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains("Applied input updates: 1."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains("Published frames: 3."));
                assert!(formatted_output.contains("Serviced JoyBus commands: 2."));
                assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
                assert!(formatted_output.contains("Session steps: 1."));
                assert!(load_console_0_line_index < load_console_1_line_index);
                assert!(load_console_1_line_index < load_console_2_line_index);
                assert!(load_console_2_line_index < input_line_index);
                assert!(input_line_index < packet_line_index);
                assert!(packet_line_index < blocked_console_0_line_index);
                assert!(blocked_console_0_line_index < blocked_console_1_line_index);
                assert!(blocked_console_1_line_index < serviced_console_0_line_index);
                assert!(serviced_console_0_line_index < serviced_console_1_line_index);
                assert!(serviced_console_1_line_index < first_frame_line_index);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn joybus_command_and_response_formatters_are_compact_and_diffable() {
        assert_eq!(
            format_game_boy_player_joybus_command(GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }),
            "Receive(0x11223344)"
        );
        assert_eq!(
            format_game_boy_player_joybus_response(GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x3A }),
            "ReceiveStatus(0x3A)"
        );
    }

    fn game_boy_player_packet_step(
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(console_index, session_step_index, command).into()
    }

    trait HeadlessGbaLinkedSessionJoybusModeScriptTestExt {
        fn with_joybus_mode_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
        ) -> Result<Self, DolrusError>
        where
            Self: Sized;
    }

    impl HeadlessGbaLinkedSessionJoybusModeScriptTestExt for HeadlessGbaLinkedSessionJoybusModeScript {
        fn with_joybus_mode_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
        ) -> Result<Self, DolrusError> {
            self.with_mode_step(game_boy_player_mode_step(console_index, session_step_index, joybus_control, joybus_status))
        }
    }

    trait HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt {
        fn with_joybus_host_transfer_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
            joybus_transmit_data: u32,
        ) -> Result<Self, DolrusError>
        where
            Self: Sized;
    }

    impl HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt for HeadlessGbaLinkedSessionJoybusHostTransferScript {
        fn with_joybus_host_transfer_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
            joybus_transmit_data: u32,
        ) -> Result<Self, DolrusError> {
            self.with_host_transfer_step(game_boy_player_host_transfer_step(
                console_index,
                session_step_index,
                joybus_control,
                joybus_status,
                joybus_transmit_data,
            ))
        }
    }

    fn game_boy_player_mode_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> HeadlessGbaLinkedSessionJoybusModeStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into()
    }

    fn game_boy_player_host_transfer_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> HeadlessGbaLinkedSessionJoybusHostTransferStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(console_index, session_step_index, joybus_control, joybus_status, joybus_transmit_data)
            .into()
    }

    fn game_boy_player_bootstrap_target(
        console_index: usize
    ) -> crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrapTarget {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into()
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-output-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }
}
