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

pub(crate) fn format_serviced_joybus_command_lines(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> Vec<String> {
    blocked_joybus_host_work_report
        .serviced_joybus_commands()
        .iter()
        .map(|serviced_joybus_command| format_serviced_joybus_command_line(blocked_joybus_host_work_report.session_step_index(), serviced_joybus_command))
        .collect()
}

pub(crate) fn format_waited_joybus_host_work_line(
    blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport,
    completed_frame_publication_count: usize,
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
        "joybus-wait session={} step={} pending-commands={} serviced-commands={} completed-frame-publications={}",
        session_id.0,
        blocked_joybus_host_work_report.session_step_index(),
        blocked_joybus_host_work_report.pending_joybus_host_command_request_count(),
        blocked_joybus_host_work_report.serviced_joybus_commands().len(),
        completed_frame_publication_count,
    )
}

pub(crate) fn format_blocked_joybus_host_work_lines(blocked_joybus_host_work_report: &HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport) -> Vec<String> {
    blocked_joybus_host_work_report
        .pending_joybus_host_command_requests()
        .iter()
        .map(|pending_request| format_blocked_joybus_host_work_line(blocked_joybus_host_work_report.session_step_index(), pending_request))
        .collect()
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

fn pending_request_session_id(pending_request: &HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest) -> SessionId {
    match pending_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request.request().console_handle().session_id,
    }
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

fn format_console_kind(console_kind: ConsoleKind) -> &'static str {
    match console_kind {
        ConsoleKind::GameCube => "GameCube",
        ConsoleKind::Wii => "Wii",
        ConsoleKind::GameBoyAdvance => "GameBoyAdvance",
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

    use super::{format_game_boy_player_joybus_command, format_game_boy_player_joybus_response};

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
}
