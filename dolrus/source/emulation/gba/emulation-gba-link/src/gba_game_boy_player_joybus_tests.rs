use std::cell::Cell;

use emulation_gba_serial::GbaSerialJoybusCommand;

use crate::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, execute_game_boy_player_joybus_command_packet};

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
        assert_eq!(
            command,
            GbaGameBoyPlayerJoybusCommand::Receive {
                received_data: 0x1122_3344,
            }
        );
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
