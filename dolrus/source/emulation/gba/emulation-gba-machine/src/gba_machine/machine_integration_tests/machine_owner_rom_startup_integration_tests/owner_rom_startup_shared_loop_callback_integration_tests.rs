use emulation_arm_core::ArmExecutionMode;

use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word, write_halfword, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_BASE_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_PROGRAM_STATUS_REGISTER_WORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_loop_test_support::{
    build_initialized_owner_rom_shared_loop_callback_machine, seed_owner_rom_shared_loop_callback_saved_context_surface,
    seed_owner_rom_shared_loop_callback_surface,
};
use super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;

#[test]
fn owner_rom_shared_startup_loop_callback_helper_returns_to_the_shared_caller_after_the_real_arm_gate_short_circuits() {
    let mut machine = build_initialized_owner_rom_shared_loop_callback_machine();
    write_word(&mut machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS, 0x0000_0000);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, 0x0096);

    let reached_shared_startup_loop_callback_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_callback_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0096);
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
fn owner_rom_shared_startup_loop_callback_helper_stack_switches_through_the_real_callback_pointer_before_returning_to_the_shared_caller() {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_STACK_FRAME_BYTE_COUNT: u32 = 9 * 4;

    let mut machine = build_initialized_owner_rom_shared_loop_callback_machine();
    let entry_stack_pointer = machine.arm7tdmi_register_file().read_register(13).unwrap();
    seed_owner_rom_shared_loop_callback_surface(
        &mut machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let reached_shared_startup_loop_callback_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_callback_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), entry_stack_pointer);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        entry_stack_pointer - OWNER_ROM_SHARED_LOOP_CALLBACK_STACK_FRAME_BYTE_COUNT
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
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
fn owner_rom_shared_startup_loop_callback_helper_restores_the_real_saved_context_path_back_to_the_shared_caller() {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_STACK_FRAME_BYTE_COUNT: u32 = 9 * 4;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_THUMB_STATE_BIT: u32 = 1 << 5;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_RESTORED_GENERAL_REGISTER_VALUES: [u32; 13] = [
        0x1111_0000,
        0x1111_0001,
        0x1111_0002,
        0x1111_0003,
        0x1111_0004,
        0x1111_0005,
        0x1111_0006,
        0x1111_0007,
        0x1111_0008,
        0x1111_0009,
        0x1111_000A,
        0x1111_000B,
        0x1111_000C,
    ];

    let mut machine = build_initialized_owner_rom_shared_loop_callback_machine();
    let entry_stack_pointer = machine.arm7tdmi_register_file().read_register(13).unwrap();
    let restored_program_status_register_bits = machine
        .arm7tdmi_register_file()
        .program_status_register()
        .bits()
        & !OWNER_ROM_SHARED_LOOP_CALLBACK_THUMB_STATE_BIT;
    let restored_context_return_address = OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS | 1;

    seed_owner_rom_shared_loop_callback_saved_context_surface(
        &mut machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        restored_context_return_address,
        restored_program_status_register_bits,
        OWNER_ROM_SHARED_LOOP_CALLBACK_RESTORED_GENERAL_REGISTER_VALUES,
    );

    let reached_shared_startup_loop_callback_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_callback_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        restored_program_status_register_bits | OWNER_ROM_SHARED_LOOP_CALLBACK_THUMB_STATE_BIT
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(13).unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
    );
    for (general_register_index, expected_general_register_value) in OWNER_ROM_SHARED_LOOP_CALLBACK_RESTORED_GENERAL_REGISTER_VALUES
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            machine
                .arm7tdmi_register_file()
                .read_register(general_register_index)
                .unwrap(),
            expected_general_register_value
        );
    }
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        entry_stack_pointer - OWNER_ROM_SHARED_LOOP_CALLBACK_STACK_FRAME_BYTE_COUNT
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        restored_context_return_address
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_PROGRAM_STATUS_REGISTER_WORD_ADDRESS),
        restored_program_status_register_bits
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_BASE_ADDRESS),
        OWNER_ROM_SHARED_LOOP_CALLBACK_RESTORED_GENERAL_REGISTER_VALUES[0]
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}
