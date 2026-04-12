use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX};

use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS,
    OWNER_ROM_RETURN_SENTINEL_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_PRODUCER_STUB_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_loop_test_support::{
    build_initialized_owner_rom_shared_loop_prepare_machine, build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_and_callback_helpers,
    build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_helper, seed_owner_rom_shared_loop_prepare_callback_node,
};
use super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;

const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS + 0x0000_0002;
const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS + 0x0000_0004;

#[test]
fn owner_rom_shared_startup_loop_prepare_helper_dispatches_a_real_callback_node_before_returning_to_the_shared_caller() {
    let mut machine = build_initialized_owner_rom_shared_loop_prepare_machine();

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );

    let reached_shared_startup_loop_prepare_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_prepare_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS), 0x0000_0001);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_shared_startup_loop_prepare_helper_consumes_a_real_startup_producer_node_before_returning_to_the_shared_caller() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS: u32 = OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_PREVIOUS_POINTER_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 0x0000_000C;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_NEXT_POINTER_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 0x0000_0010;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_FLAGS_HALFWORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 0x0000_0002;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_POINTER_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 0x0000_0018;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_COUNT_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 0x0000_0004;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_PAYLOAD_START_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 0x0000_0008;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_POINTER: u32 = 0x08CD_BD68;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_FLAGS_BYTE: u8 = 0x07;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_DESCRIPTOR_PAYLOAD: [u8; 4] = *b"GBS ";

    let mut machine = build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_helper();

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS)?;
            register_file.write_register(1, 0x0000_0001)?;
            register_file.write_register(2, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS)?;
            register_file.write_register(3, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_PRODUCER_STUB_ADDRESS + 4,
            )
        })
        .unwrap();

    let reached_prepare_producer_return_sentinel = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 262_144);

    assert!(reached_prepare_producer_return_sentinel);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_RETURN_SENTINEL_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 1)
            .unwrap(),
        0x01
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 2)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_FLAGS_BYTE
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 3)
            .unwrap(),
        0x00
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_PREVIOUS_POINTER_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_NEXT_POINTER_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_POINTER_WORD_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_POINTER
    );
    for (payload_offset, expected_payload_byte) in OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_DESCRIPTOR_PAYLOAD
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            machine
                .memory_map
                .read_u8(OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_PAYLOAD_START_ADDRESS + payload_offset as u32)
                .unwrap(),
            expected_payload_byte
        );
    }

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS + 4)
        })
        .unwrap();

    let reached_shared_startup_loop_prepare_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_prepare_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_FLAGS_HALFWORD_ADDRESS),
        0x0005
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_COUNT_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_shared_startup_loop_prepare_helper_still_requires_a_callback_surface_after_the_real_startup_producer_builds_the_node() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS: u32 = OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER;
    const OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_COUNT_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS + 0x0000_0004;

    let mut machine = build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_and_callback_helpers();

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS)?;
            register_file.write_register(1, 0x0000_0001)?;
            register_file.write_register(2, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS)?;
            register_file.write_register(3, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_PRODUCER_STUB_ADDRESS + 4,
            )
        })
        .unwrap();

    let reached_prepare_producer_return_sentinel = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 262_144);

    assert!(reached_prepare_producer_return_sentinel);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_RETURN_SENTINEL_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS), 0x0000_0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS + 4)
        })
        .unwrap();

    let reached_shared_startup_loop_prepare_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_prepare_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_PRODUCED_NODE_CALLBACK_COUNT_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS), 0x0000_0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}
