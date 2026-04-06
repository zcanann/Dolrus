use super::arm_opcode_test_support::{arm_opcode_ldr_pc_relative, arm_opcode_str_r1_to_r0_plus_offset, arm_opcode_strh_r1_to_r0_plus_offset};
use super::{
    GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand, GbaLinkedSessionJoybusHostCommandRequest,
    GbaLinkedSessionServicedJoybusHostCommand,
};

pub(crate) fn build_test_joybus_bootstrap_multiboot_payload() -> Vec<u8> {
    build_multiboot_serial_write_payload(&[
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0034,
            value: 0xC000,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0040,
            value: 0x0040,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0058,
            value: 0x0030,
        },
    ])
}

pub(crate) fn build_test_pending_joybus_host_transfer_multiboot_payload(joybus_transmit_data: u32) -> Vec<u8> {
    build_multiboot_serial_write_payload(&[
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0034,
            value: 0xC000,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0040,
            value: 0x0040,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0058,
            value: 0x0030,
        },
        TestMultibootSerialWrite::Word {
            register_offset: 0x0054,
            value: joybus_transmit_data,
        },
    ])
}

pub(crate) fn expect_game_boy_player_request(request: GbaLinkedSessionJoybusHostCommandRequest) -> GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
    match request {
        GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(request) => request,
    }
}

pub(crate) fn expect_game_boy_player_serviced_command(
    serviced_command: GbaLinkedSessionServicedJoybusHostCommand
) -> GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand {
    match serviced_command {
        GbaLinkedSessionServicedJoybusHostCommand::GameBoyPlayer(serviced_command) => serviced_command,
    }
}

enum TestMultibootSerialWrite {
    Halfword { register_offset: u16, value: u16 },
    Word { register_offset: u16, value: u32 },
}

fn build_multiboot_serial_write_payload(serial_writes: &[TestMultibootSerialWrite]) -> Vec<u8> {
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
    const GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS: u32 = 0x0400_0100;

    let instruction_word_count = 1 + serial_writes.len() * 2 + 1;
    let literal_word_count = 1 + serial_writes.len();
    let mut payload_words = Vec::with_capacity(instruction_word_count + literal_word_count);

    payload_words.push(arm_opcode_ldr_pc_relative(0, instruction_word_count as u32 * 4 - 8));
    for (write_index, serial_write) in serial_writes.iter().enumerate() {
        let literal_word_index = instruction_word_count + 1 + write_index;
        let ldr_instruction_index = 1 + write_index * 2;
        let literal_address = literal_word_index as u32 * 4;
        let pc_address = ldr_instruction_index as u32 * 4 + 8;

        payload_words.push(arm_opcode_ldr_pc_relative(1, literal_address - pc_address));
        payload_words.push(match serial_write {
            TestMultibootSerialWrite::Halfword { register_offset, .. } => arm_opcode_strh_r1_to_r0_plus_offset(*register_offset),
            TestMultibootSerialWrite::Word { register_offset, .. } => arm_opcode_str_r1_to_r0_plus_offset(*register_offset),
        });
    }
    payload_words.push(ARM_OPCODE_BRANCH_TO_SELF);
    payload_words.push(GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS);
    for serial_write in serial_writes {
        payload_words.push(match serial_write {
            TestMultibootSerialWrite::Halfword { value, .. } => u32::from(*value),
            TestMultibootSerialWrite::Word { value, .. } => *value,
        });
    }

    payload_words.into_iter().flat_map(u32::to_le_bytes).collect()
}
