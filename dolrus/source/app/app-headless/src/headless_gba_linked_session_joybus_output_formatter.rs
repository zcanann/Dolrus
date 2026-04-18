use std::collections::BTreeSet;

use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_session_types::{ConsoleKind, SessionId};

use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionServicedJoybusCommand,
};
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionAppliedJoybusModeUpdate,
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
};

const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

pub(crate) fn format_applied_joybus_mode_update_line(
    session_id: SessionId,
    applied_joybus_mode_update: &HeadlessGbaLinkedSessionAppliedJoybusModeUpdate,
) -> String {
    match applied_joybus_mode_update {
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::GameBoyPlayer(applied_joybus_mode_update) => {
            format_game_boy_player_applied_joybus_mode_update_line(session_id, applied_joybus_mode_update)
        }
    }
}

pub(crate) fn format_applied_joybus_mode_update_batch_lines(
    session_id: SessionId,
    applied_joybus_mode_updates: &[HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
) -> Vec<String> {
    if applied_joybus_mode_updates.is_empty() {
        return Vec::new();
    }

    let mut formatted_lines = vec![format_applied_joybus_mode_update_batch_line(
        session_id,
        applied_joybus_mode_updates,
    )];
    formatted_lines.extend(
        applied_joybus_mode_updates
            .iter()
            .map(|applied_joybus_mode_update| format_applied_joybus_mode_update_line(session_id, applied_joybus_mode_update)),
    );
    formatted_lines
}

pub(crate) fn format_applied_joybus_host_transfer_update_line(
    session_id: SessionId,
    applied_joybus_host_transfer_update: &HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate,
) -> String {
    match applied_joybus_host_transfer_update {
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::GameBoyPlayer(applied_joybus_host_transfer_update) => {
            format_game_boy_player_applied_joybus_host_transfer_update_line(session_id, applied_joybus_host_transfer_update)
        }
    }
}

pub(crate) fn format_applied_joybus_host_transfer_update_batch_lines(
    session_id: SessionId,
    applied_joybus_host_transfer_updates: &[HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
) -> Vec<String> {
    if applied_joybus_host_transfer_updates.is_empty() {
        return Vec::new();
    }

    let mut formatted_lines = vec![format_applied_joybus_host_transfer_update_batch_line(
        session_id,
        applied_joybus_host_transfer_updates,
    )];
    formatted_lines.extend(
        applied_joybus_host_transfer_updates
            .iter()
            .map(|applied_joybus_host_transfer_update| format_applied_joybus_host_transfer_update_line(session_id, applied_joybus_host_transfer_update)),
    );
    formatted_lines
}

pub(crate) fn format_applied_joybus_packet_update_line(
    session_id: SessionId,
    applied_joybus_packet_update: &HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate,
) -> String {
    match applied_joybus_packet_update {
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::GameBoyPlayer(applied_joybus_packet_update) => {
            format_game_boy_player_applied_joybus_packet_update_line(session_id, applied_joybus_packet_update)
        }
    }
}

pub(crate) fn format_applied_joybus_packet_update_batch_lines(
    session_id: SessionId,
    applied_joybus_packet_updates: &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
) -> Vec<String> {
    if applied_joybus_packet_updates.is_empty() {
        return Vec::new();
    }

    let mut formatted_lines = vec![format_applied_joybus_packet_update_batch_line(
        session_id,
        applied_joybus_packet_updates,
    )];
    formatted_lines.extend(
        applied_joybus_packet_updates
            .iter()
            .map(|applied_joybus_packet_update| format_applied_joybus_packet_update_line(session_id, applied_joybus_packet_update)),
    );
    formatted_lines
}

pub(crate) fn format_serviced_joybus_command_lines(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> Vec<String> {
    blocked_joybus_host_work_report
        .serviced_joybus_commands()
        .iter()
        .map(|serviced_joybus_command| format_serviced_joybus_command_line(blocked_joybus_host_work_report.session_step_index(), serviced_joybus_command))
        .collect()
}

pub(crate) fn format_serviced_joybus_command_batch_lines(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> Vec<String> {
    if blocked_joybus_host_work_report
        .serviced_joybus_commands()
        .is_empty()
    {
        return Vec::new();
    }

    let mut formatted_lines = vec![format_serviced_joybus_command_batch_line(
        blocked_joybus_host_work_report,
    )];
    formatted_lines.extend(format_serviced_joybus_command_lines(blocked_joybus_host_work_report));
    formatted_lines
}

pub(crate) fn format_waited_joybus_host_work_line(
    blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport,
    completed_frame_publication_count: usize,
    first_frame_index: Option<u64>,
    last_frame_index: Option<u64>,
) -> String {
    let session_id = blocked_joybus_host_work_report
        .pending_joybus_host_command_requests()
        .first()
        .map(pending_request_session_id)
        .or_else(|| {
            blocked_joybus_host_work_report
                .serviced_joybus_commands()
                .first()
                .map(serviced_command_session_id)
        })
        .unwrap_or(SessionId(0));

    format!(
        "joybus-wait session={} step={} pending-commands={} serviced-commands={} completed-frame-publications={} first-frame={} last-frame={}",
        session_id.0,
        blocked_joybus_host_work_report.session_step_index(),
        blocked_joybus_host_work_report.pending_joybus_host_command_request_count(),
        blocked_joybus_host_work_report.serviced_joybus_commands().len(),
        completed_frame_publication_count,
        format_optional_frame_index(first_frame_index),
        format_optional_frame_index(last_frame_index),
    )
}

pub(crate) fn format_blocked_joybus_host_work_lines(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> Vec<String> {
    blocked_joybus_host_work_report
        .pending_joybus_host_command_requests()
        .iter()
        .map(|pending_request| format_blocked_joybus_host_work_line(blocked_joybus_host_work_report.session_step_index(), pending_request))
        .collect()
}

pub(crate) fn format_blocked_joybus_host_work_batch_lines(
    blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport
) -> Vec<String> {
    if blocked_joybus_host_work_report
        .pending_joybus_host_command_requests()
        .is_empty()
    {
        return Vec::new();
    }

    let mut formatted_lines = vec![format_blocked_joybus_host_work_batch_line(
        blocked_joybus_host_work_report,
    )];
    formatted_lines.extend(format_blocked_joybus_host_work_lines(blocked_joybus_host_work_report));
    formatted_lines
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

fn format_applied_joybus_mode_update_batch_line(
    session_id: SessionId,
    applied_joybus_mode_updates: &[HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
) -> String {
    format!(
        "joybus-mode-batch session={} step={} mode-updates={} consoles={} digest=0x{:016X}",
        session_id.0,
        applied_joybus_mode_updates[0].session_step_index(),
        applied_joybus_mode_updates.len(),
        distinct_console_count_for_mode_updates(applied_joybus_mode_updates),
        applied_joybus_mode_update_batch_digest(applied_joybus_mode_updates),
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

fn format_applied_joybus_host_transfer_update_batch_line(
    session_id: SessionId,
    applied_joybus_host_transfer_updates: &[HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
) -> String {
    format!(
        "joybus-host-transfer-batch session={} step={} host-transfer-updates={} consoles={} digest=0x{:016X}",
        session_id.0,
        applied_joybus_host_transfer_updates[0].session_step_index(),
        applied_joybus_host_transfer_updates.len(),
        distinct_console_count_for_host_transfer_updates(applied_joybus_host_transfer_updates),
        applied_joybus_host_transfer_update_batch_digest(applied_joybus_host_transfer_updates),
    )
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

fn format_applied_joybus_packet_update_batch_line(
    session_id: SessionId,
    applied_joybus_packet_updates: &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
) -> String {
    format!(
        "joybus-packet-batch session={} step={} packet-updates={} consoles={} digest=0x{:016X}",
        session_id.0,
        applied_joybus_packet_updates[0].session_step_index(),
        applied_joybus_packet_updates.len(),
        distinct_console_count(applied_joybus_packet_updates),
        applied_joybus_packet_update_batch_digest(applied_joybus_packet_updates),
    )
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

fn format_serviced_joybus_command_batch_line(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> String {
    format!(
        "joybus-command-batch session={} step={} serviced-commands={} consoles={} digest=0x{:016X}",
        blocked_joybus_host_work_report_session_id(blocked_joybus_host_work_report).0,
        blocked_joybus_host_work_report.session_step_index(),
        blocked_joybus_host_work_report.serviced_joybus_commands().len(),
        distinct_console_count_for_serviced_joybus_commands(blocked_joybus_host_work_report.serviced_joybus_commands()),
        serviced_joybus_command_batch_digest(blocked_joybus_host_work_report.serviced_joybus_commands()),
    )
}

fn format_blocked_joybus_host_work_line(
    session_step_index: usize,
    pending_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest,
) -> String {
    match pending_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => {
            let console_handle = blocked_request.console_handle();
            let pending_command = blocked_request.pending_command();

            format!(
                "joybus-blocked session={} step={} console={} kind={} command={} control=0x{:04X} status=0x{:04X} transmit=0x{:08X}",
                console_handle.session_id.0,
                session_step_index,
                blocked_request.console_index(),
                format_console_kind(console_handle.console_kind),
                format_blocked_joybus_host_command_request_command(pending_request),
                pending_command.joybus_control(),
                pending_command.joybus_status(),
                pending_command.joybus_transmit_data(),
            )
        }
    }
}

fn format_blocked_joybus_host_work_batch_line(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> String {
    format!(
        "joybus-blocked-batch session={} step={} blocked-commands={} consoles={} digest=0x{:016X}",
        blocked_joybus_host_work_report_session_id(blocked_joybus_host_work_report).0,
        blocked_joybus_host_work_report.session_step_index(),
        blocked_joybus_host_work_report
            .pending_joybus_host_command_requests()
            .len(),
        distinct_console_count_for_blocked_joybus_host_command_requests(blocked_joybus_host_work_report.pending_joybus_host_command_requests()),
        blocked_joybus_host_work_batch_digest(blocked_joybus_host_work_report.pending_joybus_host_command_requests()),
    )
}

fn format_blocked_joybus_host_command_request_command(pending_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> String {
    match pending_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => {
            format_game_boy_player_joybus_command(blocked_request.pending_command().command())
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

fn pending_request_session_id(pending_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> SessionId {
    match pending_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request.console_handle().session_id,
    }
}

fn blocked_joybus_host_work_report_session_id(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> SessionId {
    blocked_joybus_host_work_report
        .pending_joybus_host_command_requests()
        .first()
        .map(pending_request_session_id)
        .or_else(|| {
            blocked_joybus_host_work_report
                .serviced_joybus_commands()
                .first()
                .map(serviced_command_session_id)
        })
        .unwrap_or(SessionId(0))
}

fn serviced_command_session_id(serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand) -> SessionId {
    match serviced_joybus_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command.request().console_handle().session_id,
    }
}

fn format_game_boy_player_joybus_command(command: GbaGameBoyPlayerJoybusCommand) -> String {
    match command {
        GbaGameBoyPlayerJoybusCommand::Poll => "Poll".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Reset => "Reset".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Receive { received_data } => format!("Receive(0x{received_data:08X})"),
        GbaGameBoyPlayerJoybusCommand::Transfer => "Transfer".to_owned(),
    }
}

fn format_game_boy_player_joybus_response(response: GbaGameBoyPlayerJoybusResponse) -> String {
    match response {
        GbaGameBoyPlayerJoybusResponse::Status { status } => format!("Status(0x{status:02X})"),
        GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status } => format!("ReceiveStatus(0x{status:02X})"),
        GbaGameBoyPlayerJoybusResponse::TransferData { transmit_data, status } => {
            format!("TransferData(0x{transmit_data:08X},0x{status:02X})")
        }
    }
}

fn format_packet_bytes(packet_bytes: &[u8]) -> String {
    let mut encoded_packet = String::from("0x");

    for packet_byte in packet_bytes {
        encoded_packet.push_str(&format!("{packet_byte:02X}"));
    }

    encoded_packet
}

fn format_optional_frame_index(frame_index: Option<u64>) -> String {
    frame_index.map_or_else(|| "none".to_owned(), |frame_index| frame_index.to_string())
}

fn distinct_console_count(applied_joybus_packet_updates: &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate]) -> usize {
    applied_joybus_packet_updates
        .iter()
        .map(packet_update_console_index)
        .collect::<BTreeSet<_>>()
        .len()
}

fn distinct_console_count_for_mode_updates(applied_joybus_mode_updates: &[HeadlessGbaLinkedSessionAppliedJoybusModeUpdate]) -> usize {
    applied_joybus_mode_updates
        .iter()
        .map(mode_update_console_index)
        .collect::<BTreeSet<_>>()
        .len()
}

fn distinct_console_count_for_host_transfer_updates(applied_joybus_host_transfer_updates: &[HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate]) -> usize {
    applied_joybus_host_transfer_updates
        .iter()
        .map(host_transfer_update_console_index)
        .collect::<BTreeSet<_>>()
        .len()
}

fn distinct_console_count_for_blocked_joybus_host_command_requests(
    blocked_joybus_host_command_requests: &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest]
) -> usize {
    blocked_joybus_host_command_requests
        .iter()
        .map(blocked_request_console_index)
        .collect::<BTreeSet<_>>()
        .len()
}

fn distinct_console_count_for_serviced_joybus_commands(serviced_joybus_commands: &[HeadlessGbaLinkedSessionServicedJoybusCommand]) -> usize {
    serviced_joybus_commands
        .iter()
        .map(serviced_command_console_index)
        .collect::<BTreeSet<_>>()
        .len()
}

fn applied_joybus_mode_update_batch_digest(applied_joybus_mode_updates: &[HeadlessGbaLinkedSessionAppliedJoybusModeUpdate]) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;

    for mode_update_count_byte in (applied_joybus_mode_updates.len() as u64).to_le_bytes() {
        digest = digest_byte(digest, mode_update_count_byte);
    }

    for applied_joybus_mode_update in applied_joybus_mode_updates {
        for console_index_byte in (mode_update_console_index(applied_joybus_mode_update) as u64).to_le_bytes() {
            digest = digest_byte(digest, console_index_byte);
        }
        for joybus_control_byte in mode_update_control(applied_joybus_mode_update).to_le_bytes() {
            digest = digest_byte(digest, joybus_control_byte);
        }
        for joybus_status_byte in mode_update_status(applied_joybus_mode_update).to_le_bytes() {
            digest = digest_byte(digest, joybus_status_byte);
        }
    }

    digest
}

fn applied_joybus_host_transfer_update_batch_digest(applied_joybus_host_transfer_updates: &[HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate]) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;

    for host_transfer_update_count_byte in (applied_joybus_host_transfer_updates.len() as u64).to_le_bytes() {
        digest = digest_byte(digest, host_transfer_update_count_byte);
    }

    for applied_joybus_host_transfer_update in applied_joybus_host_transfer_updates {
        for console_index_byte in (host_transfer_update_console_index(applied_joybus_host_transfer_update) as u64).to_le_bytes() {
            digest = digest_byte(digest, console_index_byte);
        }
        for joybus_control_byte in host_transfer_update_control(applied_joybus_host_transfer_update).to_le_bytes() {
            digest = digest_byte(digest, joybus_control_byte);
        }
        for joybus_status_byte in host_transfer_update_status(applied_joybus_host_transfer_update).to_le_bytes() {
            digest = digest_byte(digest, joybus_status_byte);
        }
        for joybus_transmit_data_byte in host_transfer_update_transmit_data(applied_joybus_host_transfer_update).to_le_bytes() {
            digest = digest_byte(digest, joybus_transmit_data_byte);
        }
    }

    digest
}

fn applied_joybus_packet_update_batch_digest(applied_joybus_packet_updates: &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate]) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;

    for packet_update_count_byte in (applied_joybus_packet_updates.len() as u64).to_le_bytes() {
        digest = digest_byte(digest, packet_update_count_byte);
    }

    for applied_joybus_packet_update in applied_joybus_packet_updates {
        for console_index_byte in (packet_update_console_index(applied_joybus_packet_update) as u64).to_le_bytes() {
            digest = digest_byte(digest, console_index_byte);
        }

        let (command_packet, command_len) = packet_update_command(applied_joybus_packet_update).encode();
        for command_length_byte in (command_len as u64).to_le_bytes() {
            digest = digest_byte(digest, command_length_byte);
        }
        for command_packet_byte in &command_packet[..command_len] {
            digest = digest_byte(digest, *command_packet_byte);
        }

        let (response_packet, response_len) = packet_update_response(applied_joybus_packet_update).encode();
        for response_length_byte in (response_len as u64).to_le_bytes() {
            digest = digest_byte(digest, response_length_byte);
        }
        for response_packet_byte in &response_packet[..response_len] {
            digest = digest_byte(digest, *response_packet_byte);
        }
    }

    digest
}

fn blocked_joybus_host_work_batch_digest(blocked_joybus_host_command_requests: &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest]) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;

    for blocked_request_count_byte in (blocked_joybus_host_command_requests.len() as u64).to_le_bytes() {
        digest = digest_byte(digest, blocked_request_count_byte);
    }

    for blocked_joybus_host_command_request in blocked_joybus_host_command_requests {
        for console_index_byte in (blocked_request_console_index(blocked_joybus_host_command_request) as u64).to_le_bytes() {
            digest = digest_byte(digest, console_index_byte);
        }

        let (command_packet, command_len) = blocked_request_command(blocked_joybus_host_command_request).encode();
        for command_length_byte in (command_len as u64).to_le_bytes() {
            digest = digest_byte(digest, command_length_byte);
        }
        for command_packet_byte in &command_packet[..command_len] {
            digest = digest_byte(digest, *command_packet_byte);
        }

        for joybus_control_byte in blocked_request_control(blocked_joybus_host_command_request).to_le_bytes() {
            digest = digest_byte(digest, joybus_control_byte);
        }
        for joybus_status_byte in blocked_request_status(blocked_joybus_host_command_request).to_le_bytes() {
            digest = digest_byte(digest, joybus_status_byte);
        }
        for joybus_transmit_data_byte in blocked_request_transmit_data(blocked_joybus_host_command_request).to_le_bytes() {
            digest = digest_byte(digest, joybus_transmit_data_byte);
        }
    }

    digest
}

fn serviced_joybus_command_batch_digest(serviced_joybus_commands: &[HeadlessGbaLinkedSessionServicedJoybusCommand]) -> u64 {
    let mut digest = FNV_OFFSET_BASIS;

    for serviced_command_count_byte in (serviced_joybus_commands.len() as u64).to_le_bytes() {
        digest = digest_byte(digest, serviced_command_count_byte);
    }

    for serviced_joybus_command in serviced_joybus_commands {
        for console_index_byte in (serviced_command_console_index(serviced_joybus_command) as u64).to_le_bytes() {
            digest = digest_byte(digest, console_index_byte);
        }

        let (command_packet, command_len) = serviced_command_command(serviced_joybus_command).encode();
        for command_length_byte in (command_len as u64).to_le_bytes() {
            digest = digest_byte(digest, command_length_byte);
        }
        for command_packet_byte in &command_packet[..command_len] {
            digest = digest_byte(digest, *command_packet_byte);
        }

        let (response_packet, response_len) = serviced_command_response(serviced_joybus_command).encode();
        for response_length_byte in (response_len as u64).to_le_bytes() {
            digest = digest_byte(digest, response_length_byte);
        }
        for response_packet_byte in &response_packet[..response_len] {
            digest = digest_byte(digest, *response_packet_byte);
        }
    }

    digest
}

fn mode_update_console_index(applied_joybus_mode_update: &HeadlessGbaLinkedSessionAppliedJoybusModeUpdate) -> usize {
    match applied_joybus_mode_update {
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.console_index(),
    }
}

fn mode_update_control(applied_joybus_mode_update: &HeadlessGbaLinkedSessionAppliedJoybusModeUpdate) -> u16 {
    match applied_joybus_mode_update {
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.joybus_control(),
    }
}

fn mode_update_status(applied_joybus_mode_update: &HeadlessGbaLinkedSessionAppliedJoybusModeUpdate) -> u16 {
    match applied_joybus_mode_update {
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.joybus_status(),
    }
}

fn host_transfer_update_console_index(applied_joybus_host_transfer_update: &HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate) -> usize {
    match applied_joybus_host_transfer_update {
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::GameBoyPlayer(applied_joybus_host_transfer_update) => {
            applied_joybus_host_transfer_update.console_index()
        }
    }
}

fn host_transfer_update_control(applied_joybus_host_transfer_update: &HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate) -> u16 {
    match applied_joybus_host_transfer_update {
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::GameBoyPlayer(applied_joybus_host_transfer_update) => {
            applied_joybus_host_transfer_update.joybus_control()
        }
    }
}

fn host_transfer_update_status(applied_joybus_host_transfer_update: &HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate) -> u16 {
    match applied_joybus_host_transfer_update {
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::GameBoyPlayer(applied_joybus_host_transfer_update) => {
            applied_joybus_host_transfer_update.joybus_status()
        }
    }
}

fn host_transfer_update_transmit_data(applied_joybus_host_transfer_update: &HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate) -> u32 {
    match applied_joybus_host_transfer_update {
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::GameBoyPlayer(applied_joybus_host_transfer_update) => {
            applied_joybus_host_transfer_update.joybus_transmit_data()
        }
    }
}

fn packet_update_console_index(applied_joybus_packet_update: &HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate) -> usize {
    match applied_joybus_packet_update {
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.console_index(),
    }
}

fn blocked_request_console_index(blocked_joybus_host_command_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> usize {
    match blocked_joybus_host_command_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request.console_index(),
    }
}

fn blocked_request_command(blocked_joybus_host_command_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> GbaGameBoyPlayerJoybusCommand {
    match blocked_joybus_host_command_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request.pending_command().command(),
    }
}

fn blocked_request_control(blocked_joybus_host_command_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> u16 {
    match blocked_joybus_host_command_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request.pending_command().joybus_control(),
    }
}

fn blocked_request_status(blocked_joybus_host_command_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> u16 {
    match blocked_joybus_host_command_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request.pending_command().joybus_status(),
    }
}

fn blocked_request_transmit_data(blocked_joybus_host_command_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> u32 {
    match blocked_joybus_host_command_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request.pending_command().joybus_transmit_data(),
    }
}

fn serviced_command_console_index(serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand) -> usize {
    match serviced_joybus_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command.request().console_index(),
    }
}

fn serviced_command_command(serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand) -> GbaGameBoyPlayerJoybusCommand {
    match serviced_joybus_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command.request().pending_command().command(),
    }
}

fn serviced_command_response(serviced_joybus_command: &HeadlessGbaLinkedSessionServicedJoybusCommand) -> GbaGameBoyPlayerJoybusResponse {
    match serviced_joybus_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command.response(),
    }
}

fn packet_update_command(applied_joybus_packet_update: &HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate) -> GbaGameBoyPlayerJoybusCommand {
    match applied_joybus_packet_update {
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.command(),
    }
}

fn packet_update_response(applied_joybus_packet_update: &HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate) -> GbaGameBoyPlayerJoybusResponse {
    match applied_joybus_packet_update {
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.response(),
    }
}

fn digest_byte(
    digest: u64,
    byte: u8,
) -> u64 {
    (digest ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn format_console_kind(console_kind: ConsoleKind) -> &'static str {
    match console_kind {
        ConsoleKind::GameCube => "GameCube",
        ConsoleKind::Wii => "Wii",
        ConsoleKind::GameBoyAdvance => "GameBoyAdvance",
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::GbaGameBoyPlayerPendingJoybusHostCommand;
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
    use emulation_session_orchestrator::{
        GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionJoybusHostCommandRequest,
        GbaLinkedSessionServicedJoybusHostCommand,
    };
    use emulation_session_types::SessionId;
    use emulation_session_types::{ConsoleHandle, ConsoleKind};

    use super::{
        format_applied_joybus_host_transfer_update_batch_lines, format_applied_joybus_mode_update_batch_lines, format_applied_joybus_packet_update_batch_lines,
        format_blocked_joybus_host_work_batch_lines, format_game_boy_player_joybus_command, format_game_boy_player_joybus_response,
        format_serviced_joybus_command_batch_lines, format_waited_joybus_host_work_line,
    };
    use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
    };
    use crate::headless_gba_linked_session_applied_joybus_mode_update::{
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
    };
    use crate::headless_gba_linked_session_applied_joybus_packet_update::{
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
    };
    use crate::headless_gba_linked_session_driver_reporting::{
        HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionServicedJoybusCommand,
    };

    #[test]
    fn joybus_command_formatter_is_compact_and_diffable() {
        assert_eq!(
            format_game_boy_player_joybus_command(GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }),
            "Receive(0x11223344)"
        );
    }

    #[test]
    fn joybus_response_formatter_is_compact_and_diffable() {
        assert_eq!(
            format_game_boy_player_joybus_response(GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x3A }),
            "ReceiveStatus(0x3A)"
        );
    }

    #[test]
    fn joybus_mode_batch_formatter_is_stable_and_diffable() {
        let mode_updates = vec![
            HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(4, 0, 0x0040, 0x0030)),
            HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(4, 2, 0x0000, 0x0008)),
        ];

        let formatted_lines = format_applied_joybus_mode_update_batch_lines(SessionId(41), &mode_updates);

        assert_eq!(formatted_lines.len(), 3);
        assert!(formatted_lines[0].starts_with("joybus-mode-batch session=41 step=4 mode-updates=2 consoles=2 digest=0x"));
        assert_eq!(
            formatted_lines[1],
            "joybus-mode-update session=41 step=4 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030"
        );
        assert_eq!(
            formatted_lines[2],
            "joybus-mode-update session=41 step=4 console=2 kind=GameBoyAdvance control=0x0000 status=0x0008"
        );
    }

    #[test]
    fn joybus_host_transfer_batch_formatter_is_stable_and_diffable() {
        let host_transfer_updates = vec![
            HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(
                4,
                0,
                0x0040,
                0x0030,
                0x1122_3344,
            )),
            HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(
                4,
                2,
                0x0000,
                0x0008,
                0x5566_7788,
            )),
        ];

        let formatted_lines = format_applied_joybus_host_transfer_update_batch_lines(SessionId(41), &host_transfer_updates);

        assert_eq!(formatted_lines.len(), 3);
        assert!(formatted_lines[0].starts_with("joybus-host-transfer-batch session=41 step=4 host-transfer-updates=2 consoles=2 digest=0x"));
        assert_eq!(
            formatted_lines[1],
            "joybus-host-transfer-update session=41 step=4 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030 transmit=0x11223344"
        );
        assert_eq!(
            formatted_lines[2],
            "joybus-host-transfer-update session=41 step=4 console=2 kind=GameBoyAdvance control=0x0000 status=0x0008 transmit=0x55667788"
        );
    }

    #[test]
    fn joybus_packet_batch_formatter_is_stable_and_diffable() {
        let packet_updates = vec![
            HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                4,
                0,
                GbaGameBoyPlayerJoybusCommand::Poll,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
            )),
            HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                4,
                2,
                GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
                GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x02 },
            )),
        ];

        let formatted_lines = format_applied_joybus_packet_update_batch_lines(SessionId(41), &packet_updates);

        assert_eq!(formatted_lines.len(), 3);
        assert!(formatted_lines[0].starts_with("joybus-packet-batch session=41 step=4 packet-updates=2 consoles=2 digest=0x"));
        assert_eq!(
            formatted_lines[1],
            "joybus-packet-update session=41 step=4 console=0 kind=GameBoyAdvance command=Poll command-packet=0x00 response=Status(0x30) response-packet=0x000430"
        );
        assert_eq!(
            formatted_lines[2],
            "joybus-packet-update session=41 step=4 console=2 kind=GameBoyAdvance command=Receive(0x11223344) command-packet=0x1544332211 response=ReceiveStatus(0x02) response-packet=0x02"
        );
    }

    #[test]
    fn joybus_blocked_batch_formatter_is_stable_and_diffable() {
        let session_id = SessionId(41);
        let blocked_report = build_blocked_joybus_host_work_report(session_id);

        let formatted_lines = format_blocked_joybus_host_work_batch_lines(&blocked_report);

        assert_eq!(formatted_lines.len(), 3);
        assert!(formatted_lines[0].starts_with("joybus-blocked-batch session=41 step=4 blocked-commands=2 consoles=2 digest=0x"));
        assert_eq!(
            formatted_lines[1],
            "joybus-blocked session=41 step=4 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344"
        );
        assert_eq!(
            formatted_lines[2],
            "joybus-blocked session=41 step=4 console=2 kind=GameBoyAdvance command=Poll control=0x0040 status=0x0030 transmit=0x00000000"
        );
    }

    #[test]
    fn joybus_command_batch_formatter_is_stable_and_diffable() {
        let session_id = SessionId(41);
        let blocked_report = build_blocked_joybus_host_work_report(session_id);

        let formatted_lines = format_serviced_joybus_command_batch_lines(&blocked_report);

        assert_eq!(formatted_lines.len(), 3);
        assert!(formatted_lines[0].starts_with("joybus-command-batch session=41 step=4 serviced-commands=2 consoles=2 digest=0x"));
        assert_eq!(
            formatted_lines[1],
            "joybus-command session=41 step=4 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)"
        );
        assert_eq!(
            formatted_lines[2],
            "joybus-command session=41 step=4 console=2 kind=GameBoyAdvance command=Poll response=Status(0x30)"
        );
    }

    #[test]
    fn joybus_wait_formatter_describes_completed_frame_ranges() {
        let session_id = SessionId(41);
        let blocked_report = build_blocked_joybus_host_work_report(session_id);

        let formatted_line = format_waited_joybus_host_work_line(&blocked_report, 3, Some(2), Some(4));

        assert_eq!(
            formatted_line,
            "joybus-wait session=41 step=4 pending-commands=2 serviced-commands=2 completed-frame-publications=3 first-frame=2 last-frame=4"
        );
    }

    #[test]
    fn joybus_blocked_batch_digest_distinguishes_count_drift_from_console_order_drift() {
        let session_id = SessionId(41);
        let baseline_batch_line = format_blocked_joybus_host_work_batch_lines(&build_blocked_joybus_host_work_report(session_id))[0].clone();
        let count_drift_batch_line = format_blocked_joybus_host_work_batch_lines(&build_count_drift_blocked_joybus_host_work_report(session_id))[0].clone();
        let order_drift_batch_line =
            format_blocked_joybus_host_work_batch_lines(&build_console_order_drift_blocked_joybus_host_work_report(session_id))[0].clone();

        assert_ne!(baseline_batch_line, count_drift_batch_line);
        assert_ne!(baseline_batch_line, order_drift_batch_line);
        assert_ne!(count_drift_batch_line, order_drift_batch_line);
        assert!(baseline_batch_line.starts_with("joybus-blocked-batch session=41 step=4 blocked-commands=2 consoles=2 digest=0x"));
        assert!(count_drift_batch_line.starts_with("joybus-blocked-batch session=41 step=4 blocked-commands=1 consoles=1 digest=0x"));
        assert!(order_drift_batch_line.starts_with("joybus-blocked-batch session=41 step=4 blocked-commands=2 consoles=2 digest=0x"));
        assert_ne!(extract_batch_digest(&baseline_batch_line), extract_batch_digest(&count_drift_batch_line));
        assert_ne!(extract_batch_digest(&baseline_batch_line), extract_batch_digest(&order_drift_batch_line));
    }

    #[test]
    fn joybus_command_batch_digest_distinguishes_count_drift_from_console_order_drift() {
        let session_id = SessionId(41);
        let baseline_batch_line = format_serviced_joybus_command_batch_lines(&build_blocked_joybus_host_work_report(session_id))[0].clone();
        let count_drift_batch_line = format_serviced_joybus_command_batch_lines(&build_count_drift_blocked_joybus_host_work_report(session_id))[0].clone();
        let order_drift_batch_line =
            format_serviced_joybus_command_batch_lines(&build_console_order_drift_blocked_joybus_host_work_report(session_id))[0].clone();

        assert_ne!(baseline_batch_line, count_drift_batch_line);
        assert_ne!(baseline_batch_line, order_drift_batch_line);
        assert_ne!(count_drift_batch_line, order_drift_batch_line);
        assert!(baseline_batch_line.starts_with("joybus-command-batch session=41 step=4 serviced-commands=2 consoles=2 digest=0x"));
        assert!(count_drift_batch_line.starts_with("joybus-command-batch session=41 step=4 serviced-commands=1 consoles=1 digest=0x"));
        assert!(order_drift_batch_line.starts_with("joybus-command-batch session=41 step=4 serviced-commands=2 consoles=2 digest=0x"));
        assert_ne!(extract_batch_digest(&baseline_batch_line), extract_batch_digest(&count_drift_batch_line));
        assert_ne!(extract_batch_digest(&baseline_batch_line), extract_batch_digest(&order_drift_batch_line));
    }

    fn build_blocked_joybus_host_work_report(session_id: SessionId) -> HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
        build_custom_blocked_joybus_host_work_report(
            session_id,
            &[
                TestJoybusBatchEntry::Transfer {
                    console_index: 0,
                    joybus_control: 0x0000,
                    joybus_status: 0x0008,
                    joybus_transmit_data: 0x1122_3344,
                    response: GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x08,
                    },
                },
                TestJoybusBatchEntry::Poll {
                    console_index: 2,
                    joybus_control: 0x0040,
                    joybus_status: 0x0030,
                    response: GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                },
            ],
        )
    }

    fn build_count_drift_blocked_joybus_host_work_report(session_id: SessionId) -> HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
        build_custom_blocked_joybus_host_work_report(
            session_id,
            &[TestJoybusBatchEntry::Transfer {
                console_index: 0,
                joybus_control: 0x0000,
                joybus_status: 0x0008,
                joybus_transmit_data: 0x1122_3344,
                response: GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x08,
                },
            }],
        )
    }

    fn build_console_order_drift_blocked_joybus_host_work_report(session_id: SessionId) -> HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
        build_custom_blocked_joybus_host_work_report(
            session_id,
            &[
                TestJoybusBatchEntry::Poll {
                    console_index: 2,
                    joybus_control: 0x0040,
                    joybus_status: 0x0030,
                    response: GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                },
                TestJoybusBatchEntry::Transfer {
                    console_index: 0,
                    joybus_control: 0x0000,
                    joybus_status: 0x0008,
                    joybus_transmit_data: 0x1122_3344,
                    response: GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x08,
                    },
                },
            ],
        )
    }

    fn build_custom_blocked_joybus_host_work_report(
        session_id: SessionId,
        batch_entries: &[TestJoybusBatchEntry],
    ) -> HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
        let mut pending_requests = Vec::with_capacity(batch_entries.len());
        let mut serviced_commands = Vec::with_capacity(batch_entries.len());

        for batch_entry in batch_entries {
            let console_handle = ConsoleHandle::new(session_id, batch_entry.console_index(), ConsoleKind::GameBoyAdvance);
            let pending_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(console_handle, batch_entry.pending_command());
            let response = batch_entry.response();

            pending_requests.push(GbaLinkedSessionJoybusHostCommandRequest::from(pending_request));
            serviced_commands.push(HeadlessGbaLinkedSessionServicedJoybusCommand::from(
                GbaLinkedSessionServicedJoybusHostCommand::game_boy_player(pending_request, response),
            ));
        }

        HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::new(4, GbaLinkedSessionBlockedJoybusHostWorkBatch::new(pending_requests, serviced_commands))
    }

    fn extract_batch_digest(batch_line: &str) -> &str {
        batch_line
            .split("digest=0x")
            .nth(1)
            .expect("expected batch line to contain a digest")
    }

    #[derive(Clone, Copy)]
    enum TestJoybusBatchEntry {
        Transfer {
            console_index: u8,
            joybus_control: u16,
            joybus_status: u16,
            joybus_transmit_data: u32,
            response: GbaGameBoyPlayerJoybusResponse,
        },
        Poll {
            console_index: u8,
            joybus_control: u16,
            joybus_status: u16,
            response: GbaGameBoyPlayerJoybusResponse,
        },
    }

    impl TestJoybusBatchEntry {
        fn console_index(self) -> u8 {
            match self {
                Self::Transfer { console_index, .. } | Self::Poll { console_index, .. } => console_index,
            }
        }

        fn pending_command(self) -> GbaGameBoyPlayerPendingJoybusHostCommand {
            match self {
                Self::Transfer {
                    joybus_control,
                    joybus_status,
                    joybus_transmit_data,
                    ..
                } => {
                    GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, joybus_control, joybus_status, joybus_transmit_data)
                }
                Self::Poll {
                    joybus_control, joybus_status, ..
                } => GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Poll, joybus_control, joybus_status, 0),
            }
        }

        fn response(self) -> GbaGameBoyPlayerJoybusResponse {
            match self {
                Self::Transfer { response, .. } | Self::Poll { response, .. } => response,
            }
        }
    }
}
