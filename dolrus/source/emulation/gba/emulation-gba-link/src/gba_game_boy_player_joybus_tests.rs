use std::cell::Cell;

use emulation_gba_io::GbaIoRegisterBank;
use emulation_gba_serial::{GbaSerialController, GbaSerialJoybusCommand};

use crate::{
    GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand, execute_game_boy_player_joybus_command,
    execute_game_boy_player_joybus_command_packet, execute_pending_game_boy_player_joybus_command, execute_pending_game_boy_player_joybus_command_packet,
};

#[test]
fn game_boy_player_commands_round_trip_through_serial_commands_and_wire_bytes() {
    let command_cases = [
        (GbaGameBoyPlayerJoybusCommand::Poll, [0x00, 0x00, 0x00, 0x00, 0x00], 1),
        (GbaGameBoyPlayerJoybusCommand::Reset, [0xFF, 0x00, 0x00, 0x00, 0x00], 1),
        (
            GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
            [0x15, 0x44, 0x33, 0x22, 0x11],
            5,
        ),
        (GbaGameBoyPlayerJoybusCommand::Transfer, [0x14, 0x00, 0x00, 0x00, 0x00], 1),
    ];

    for (command, expected_bytes, expected_len) in command_cases {
        let (encoded_bytes, encoded_len) = command.encode();
        let decoded_command = GbaGameBoyPlayerJoybusCommand::decode(&encoded_bytes[..encoded_len]).unwrap();

        assert_eq!(encoded_bytes, expected_bytes);
        assert_eq!(encoded_len, expected_len);
        assert_eq!(decoded_command, command);
        assert_eq!(
            GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(command.as_serial_joybus_command()),
            command
        );
    }
}

#[test]
fn game_boy_player_command_decoding_rejects_invalid_lengths_and_unknown_command_bytes() {
    let invalid_length_error = GbaGameBoyPlayerJoybusCommand::decode(&[0x15, 0x44]).unwrap_err();
    let unknown_command_error = GbaGameBoyPlayerJoybusCommand::decode(&[0x99]).unwrap_err();

    assert_eq!(
        invalid_length_error.message(),
        "game boy player receive packets must contain 5 bytes, but 2 were provided"
    );
    assert_eq!(unknown_command_error.message(), "game boy player joybus command byte 0x99 is not supported");
}

#[test]
fn game_boy_player_responses_round_trip_through_wire_bytes() {
    let response_cases = [
        (
            GbaGameBoyPlayerJoybusCommand::Poll,
            GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
            [0x00, 0x04, 0x30, 0x00, 0x00],
            3,
        ),
        (
            GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
            GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x02 },
            [0x02, 0x00, 0x00, 0x00, 0x00],
            1,
        ),
        (
            GbaGameBoyPlayerJoybusCommand::Transfer,
            GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            },
            [0x44, 0x33, 0x22, 0x11, 0x38],
            5,
        ),
    ];

    for (command, response, expected_bytes, expected_len) in response_cases {
        let (encoded_bytes, encoded_len) = response.encode();
        let decoded_response = GbaGameBoyPlayerJoybusResponse::decode(command, &encoded_bytes[..encoded_len]).unwrap();

        assert_eq!(encoded_bytes, expected_bytes);
        assert_eq!(encoded_len, expected_len);
        assert_eq!(decoded_response, response);
    }
}

#[test]
fn game_boy_player_response_decoding_rejects_invalid_status_headers() {
    let invalid_status_header = GbaGameBoyPlayerJoybusResponse::decode(GbaGameBoyPlayerJoybusCommand::Reset, &[0x01, 0x04, 0x30]).unwrap_err();
    let invalid_transfer_length = GbaGameBoyPlayerJoybusResponse::decode(GbaGameBoyPlayerJoybusCommand::Transfer, &[0x44, 0x33]).unwrap_err();

    assert_eq!(
        invalid_status_header.message(),
        "game boy player status responses must start with [00, 04], but [01, 04] was returned"
    );
    assert_eq!(
        invalid_transfer_length.message(),
        "game boy player transfer responses must contain 5 bytes, but 2 were provided"
    );
}

#[test]
fn game_boy_player_command_conversions_match_serial_joybus_variants() {
    assert_eq!(
        GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(GbaSerialJoybusCommand::Poll),
        GbaGameBoyPlayerJoybusCommand::Poll
    );
    assert_eq!(
        GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(GbaSerialJoybusCommand::Reset),
        GbaGameBoyPlayerJoybusCommand::Reset
    );
    assert_eq!(
        GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 }),
        GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }
    );
    assert_eq!(
        GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(GbaSerialJoybusCommand::Transfer),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
}

#[test]
fn game_boy_player_packet_exchange_decodes_commands_and_reencodes_responses() {
    let (response_packet, response_len) = execute_game_boy_player_joybus_command_packet(&[0x15, 0x44, 0x33, 0x22, 0x11], |command| {
        assert_eq!(command, GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 });
        Ok(GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x02 })
    })
    .unwrap();

    assert_eq!(&response_packet[..response_len], &[0x02]);
}

#[test]
fn game_boy_player_packet_exchange_rejects_invalid_packets_without_calling_the_executor() {
    let executor_was_called = Cell::new(false);
    let packet_error = execute_game_boy_player_joybus_command_packet(&[0x15, 0x44], |_command| {
        executor_was_called.set(true);
        Ok(GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x02 })
    })
    .unwrap_err();

    assert_eq!(
        packet_error.message(),
        "game boy player receive packets must contain 5 bytes, but 2 were provided"
    );
    assert!(!executor_was_called.get());
}

#[test]
fn game_boy_player_packet_exchange_propagates_executor_failures_after_decoding() {
    let executor_error = execute_game_boy_player_joybus_command_packet(&[0x14], |command| {
        assert_eq!(command, GbaGameBoyPlayerJoybusCommand::Transfer);
        Err(common_errors::DolrusError::new("test packet exchange executor failure"))
    })
    .unwrap_err();

    assert_eq!(executor_error.message(), "test packet exchange executor failure");
}

#[test]
fn game_boy_player_command_execution_bridges_serial_outcomes_into_typed_responses() {
    let response = execute_game_boy_player_joybus_command(GbaGameBoyPlayerJoybusCommand::Transfer, |serial_command| {
        assert_eq!(serial_command, GbaSerialJoybusCommand::Transfer);
        execute_test_serial_joybus_command(serial_command)
    })
    .unwrap();

    assert_eq!(
        response,
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
}

#[test]
fn game_boy_player_command_execution_propagates_serial_executor_failures() {
    let executor_error = execute_game_boy_player_joybus_command(GbaGameBoyPlayerJoybusCommand::Poll, |serial_command| {
        assert_eq!(serial_command, GbaSerialJoybusCommand::Poll);
        Err(common_errors::DolrusError::new("test command execution failure"))
    })
    .unwrap_err();

    assert_eq!(executor_error.message(), "test command execution failure");
}

#[test]
fn game_boy_player_pending_command_execution_validates_the_snapshot_then_bridges_serial_outcomes() {
    let pending_command = GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0008, 0x1122_3344);
    let response = execute_pending_game_boy_player_joybus_command(pending_command, 1, GbaGameBoyPlayerJoybusCommand::Transfer, |serial_command| {
        assert_eq!(serial_command, GbaSerialJoybusCommand::Transfer);
        execute_test_serial_joybus_command(serial_command)
    })
    .unwrap();

    assert_eq!(
        response,
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
}

#[test]
fn game_boy_player_pending_command_packet_execution_rejects_mismatched_packets_without_calling_the_executor() {
    let executor_was_called = Cell::new(false);
    let pending_command = GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0008, 0x1122_3344);
    let packet_error = execute_pending_game_boy_player_joybus_command_packet(pending_command, 4, &[0x00], |_serial_command| {
        executor_was_called.set(true);
        execute_test_serial_joybus_command(GbaSerialJoybusCommand::Poll)
    })
    .unwrap_err();

    assert_eq!(
        packet_error.message(),
        "gba linked session expected pending Game Boy Player JoyBus command Transfer for console 4, but received Poll"
    );
    assert!(!executor_was_called.get());
}

#[test]
fn game_boy_player_pending_joybus_host_command_snapshots_pending_transfer_state() {
    let serial_port_state = build_pending_transfer_serial_port_state(0x0040, None, 0x1122_3344);
    let pending_command = GbaGameBoyPlayerPendingJoybusHostCommand::from_serial_port_state(&serial_port_state).unwrap();

    assert_eq!(pending_command.command(), GbaGameBoyPlayerJoybusCommand::Transfer);
    assert_eq!(pending_command.joybus_control(), 0x0040);
    assert_eq!(pending_command.joybus_status(), 0x0008);
    assert_eq!(pending_command.joybus_transmit_data(), 0x1122_3344);
    pending_command
        .validate_command(GbaGameBoyPlayerJoybusCommand::Transfer, 0)
        .unwrap();
    pending_command
        .validate_serial_port_state(&serial_port_state, 0)
        .unwrap();
}

#[test]
fn game_boy_player_pending_joybus_host_command_rejects_mismatched_wire_commands() {
    let pending_command = GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0008, 0x1122_3344);

    let command_error = pending_command
        .validate_command(GbaGameBoyPlayerJoybusCommand::Poll, 2)
        .unwrap_err();

    assert_eq!(
        command_error.message(),
        "gba linked session expected pending Game Boy Player JoyBus command Transfer for console 2, but received Poll"
    );
}

#[test]
fn game_boy_player_pending_joybus_host_command_rejects_changed_transfer_payload() {
    let pending_command = GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0008, 0x1122_3344);
    let changed_serial_port_state = build_pending_transfer_serial_port_state(0x0040, None, 0x5566_7788);

    let validation_error = pending_command
        .validate_serial_port_state(&changed_serial_port_state, 1)
        .unwrap_err();

    assert_eq!(
        validation_error.message(),
        "gba linked session pending JoyBus host command for console 1 changed JoyBus transfer payload from 0x11223344 to 0x55667788 before the request was serviced"
    );
}

#[test]
fn game_boy_player_pending_joybus_host_command_rejects_cleared_pending_host_work() {
    let pending_command = GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0008, 0x1122_3344);
    let cleared_serial_port_state = build_serviced_transfer_serial_port_state();

    let validation_error = pending_command
        .validate_serial_port_state(&cleared_serial_port_state, 3)
        .unwrap_err();

    assert_eq!(
        validation_error.message(),
        "gba linked session no longer has a pending JoyBus host command for console 3 while servicing Transfer"
    );
}

fn build_pending_transfer_serial_port_state(
    joybus_control: u16,
    joybus_status: Option<u16>,
    joybus_transmit_data: u32,
) -> emulation_gba_serial::GbaSerialPortState {
    let mut serial_controller = GbaSerialController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    serial_controller
        .write_joybus_control(&mut register_bank, joybus_control)
        .unwrap();
    if let Some(joybus_status) = joybus_status {
        serial_controller
            .write_joybus_status(&mut register_bank, joybus_status)
            .unwrap();
    }
    serial_controller
        .write_joybus_transmit_data(&mut register_bank, joybus_transmit_data)
        .unwrap();

    serial_controller.port_state(&register_bank).unwrap()
}

fn build_serviced_transfer_serial_port_state() -> emulation_gba_serial::GbaSerialPortState {
    let serial_controller = GbaSerialController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let mut serial_controller = serial_controller;
    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    serial_controller
        .write_joybus_control(&mut register_bank, 0x0040)
        .unwrap();
    serial_controller
        .write_joybus_transmit_data(&mut register_bank, 0x1122_3344)
        .unwrap();
    serial_controller
        .execute_joybus_command(&mut register_bank, GbaSerialJoybusCommand::Transfer)
        .unwrap();

    serial_controller.port_state(&register_bank).unwrap()
}

fn execute_test_serial_joybus_command(
    command: GbaSerialJoybusCommand
) -> Result<emulation_gba_serial::GbaSerialJoybusCommandOutcome, common_errors::DolrusError> {
    let mut serial_controller = GbaSerialController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    serial_controller
        .write_joybus_control(&mut register_bank, 0x0040)
        .unwrap();
    serial_controller
        .write_joybus_status(&mut register_bank, 0x0038)
        .unwrap();
    serial_controller
        .write_joybus_transmit_data(&mut register_bank, 0x1122_3344)
        .unwrap();

    serial_controller.execute_joybus_command(&mut register_bank, command)
}
