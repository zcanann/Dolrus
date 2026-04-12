use super::super::super::GbaMachine;
use super::support::{
    OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
    OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, assert_no_pending_dma, build_owner_rom_test_cartridge,
    copy_owner_rom_startup_loop_front_bytes, copy_owner_rom_startup_mode_branch_bytes, initialize_owner_rom_shared_startup_loop_entry_state,
    step_machine_until_current_instruction_address, write_owner_rom_common_startup_scaffolding, write_owner_rom_startup_loop_front_return_stubs,
};

#[test]
fn owner_rom_startup_loop_front_reaches_first_post_loop_helper_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);
    let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();

    assert_eq!(current_instruction_address, Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS));
    assert!(reached_startup_loop_front_block_end);
    assert_eq!(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 0x0801_7E1C);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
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
