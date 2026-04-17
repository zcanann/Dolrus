use super::super::super::super::GbaMachine;
use super::super::super::machine_test_support::{write_halfword, write_word};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_CONTEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_OUTPUT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_BASE_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_PROGRAM_STATUS_REGISTER_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS,
};

pub(in super::super) fn seed_owner_rom_tail_prepare_context_and_output(
    machine: &mut GbaMachine,
    context_address: u32,
    output_address: u32,
) {
    const OWNER_ROM_TAIL_PREPARE_MODE_BYTE_OFFSET: u32 = 0;
    const OWNER_ROM_TAIL_PREPARE_STATE_BYTE_OFFSET: u32 = 1;
    const OWNER_ROM_TAIL_PREPARE_LOW_NIBBLE_SOURCE_BYTE_OFFSET: u32 = 2;
    const OWNER_ROM_TAIL_PREPARE_HIGH_NIBBLE_SOURCE_BYTE_OFFSET: u32 = 3;
    const OWNER_ROM_TAIL_PREPARE_FLAG_SOURCE_BYTE_OFFSET: u32 = 7;
    const OWNER_ROM_TAIL_PREPARE_PROGRESS_SOURCE_BYTE_OFFSET: u32 = 8;
    const OWNER_ROM_TAIL_PREPARE_STEP_COUNTER_BYTE_OFFSET: u32 = 0x0B;
    const OWNER_ROM_TAIL_PREPARE_GATE_WORD_OFFSET: u32 = 0x18;

    write_word(machine, OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_CONTEXT_POINTER_SLOT_ADDRESS, context_address);
    write_word(machine, OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_OUTPUT_POINTER_SLOT_ADDRESS, output_address);
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_MODE_BYTE_OFFSET, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_STATE_BYTE_OFFSET, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_LOW_NIBBLE_SOURCE_BYTE_OFFSET, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_HIGH_NIBBLE_SOURCE_BYTE_OFFSET, 0x02)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_FLAG_SOURCE_BYTE_OFFSET, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_PROGRESS_SOURCE_BYTE_OFFSET, 0x08)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_STEP_COUNTER_BYTE_OFFSET, 0x10)
        .unwrap();
    write_word(machine, context_address + OWNER_ROM_TAIL_PREPARE_GATE_WORD_OFFSET, 0x0000_0017);
    machine.memory_map.write_u8(output_address, 0x00).unwrap();
    machine.memory_map.write_u8(output_address + 1, 0x00).unwrap();
}

pub(in super::super) fn seed_owner_rom_shared_loop_prepare_callback_node(
    machine: &mut GbaMachine,
    node_address: u32,
    callback_descriptor_address: u32,
) {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_OFFSET: u32 = 0x0000_0002;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_OFFSET: u32 = 0x0000_0004;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_NEXT_POINTER_WORD_OFFSET: u32 = 0x0000_0010;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_DESCRIPTOR_POINTER_WORD_OFFSET: u32 = 0x0000_0018;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ARGUMENT_OFFSET_HALFWORD_OFFSET: u32 = 0x0000_0008;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_CALLBACK_POINTER_WORD_OFFSET: u32 = 0x0000_000C;

    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS, node_address);
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS, 0x0000_0000);
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS, 0x0000_0000);
    write_halfword(machine, node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_OFFSET, 0x0001);
    write_word(
        machine,
        node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_OFFSET,
        0x0000_0000,
    );
    write_word(machine, node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_NEXT_POINTER_WORD_OFFSET, 0x0000_0000);
    write_word(
        machine,
        node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_DESCRIPTOR_POINTER_WORD_OFFSET,
        callback_descriptor_address,
    );
    write_halfword(
        machine,
        callback_descriptor_address + OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ARGUMENT_OFFSET_HALFWORD_OFFSET,
        0x0000,
    );
    write_word(
        machine,
        callback_descriptor_address + OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_CALLBACK_POINTER_WORD_OFFSET,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS | 1,
    );
}

pub(in super::super) fn seed_owner_rom_shared_loop_callback_surface(
    machine: &mut GbaMachine,
    callback_pointer: u32,
    alternate_stack_pointer: u32,
    callback_gate_byte: u8,
) {
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS, callback_pointer);
    write_halfword(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, 0x0096);
    write_word(
        machine,
        OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS,
        alternate_stack_pointer,
    );
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS, 0x0000_0000);
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS, 0x0000_0000);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS, callback_gate_byte)
        .unwrap();
}

pub(in super::super) fn seed_owner_rom_shared_loop_callback_saved_context_surface(
    machine: &mut GbaMachine,
    callback_pointer: u32,
    alternate_stack_pointer: u32,
    restored_context_return_address: u32,
    restored_program_status_register_bits: u32,
    restored_general_register_values: [u32; 13],
) {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_GATE_OPEN_BYTE: u8 = 0x01;

    seed_owner_rom_shared_loop_callback_surface(
        machine,
        callback_pointer,
        alternate_stack_pointer,
        OWNER_ROM_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_GATE_OPEN_BYTE,
    );
    write_word(
        machine,
        OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS,
        restored_context_return_address,
    );
    for (general_register_index, general_register_value) in restored_general_register_values.into_iter().enumerate() {
        write_word(
            machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_BASE_ADDRESS + (general_register_index as u32 * 4),
            general_register_value,
        );
    }
    write_word(
        machine,
        OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_PROGRAM_STATUS_REGISTER_WORD_ADDRESS,
        restored_program_status_register_bits,
    );
}
