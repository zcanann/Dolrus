use emulation_arm_core::ArmExecutionMode;

use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, write_halfword, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_loop_test_support::build_initialized_owner_rom_shared_loop_callback_machine;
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
