use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::super::GbaMachine;
use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword, read_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS,
    OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER,
    OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS,
    OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS, OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS,
    OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS, OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER,
    OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS,
    OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
    OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS,
};
use super::owner_rom_startup_machine_state_support::{
    initialize_owner_rom_follow_on_startup_state, initialize_owner_rom_hardware_setup_startup_state, step_machine_until_current_instruction_address,
};
use super::owner_rom_startup_rom_support::{
    build_owner_rom_test_cartridge, copy_owner_rom_blank_save_init_function_bytes, copy_owner_rom_startup_follow_on_bytes,
    copy_owner_rom_startup_hardware_setup_bytes, copy_owner_rom_startup_mode_branch_bytes, copy_owner_rom_startup_prologue_continuation_bytes,
    copy_owner_rom_startup_prologue_function_bytes, write_allocator_return_stub_to_rom, write_allocator_return_stub_to_rom_address,
    write_owner_rom_common_startup_scaffolding, write_owner_rom_follow_on_return_stubs, write_owner_rom_hardware_setup_return_stubs,
    write_owner_rom_mode_branch_return_stubs, write_owner_rom_mode_query_stub_to_rom,
};

#[test]
fn owner_rom_follow_on_startup_configures_runtime_tables_and_allocates_follow_on_state_before_hardware_setup() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_follow_on_startup_state(&mut machine);

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0080
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS), 0x03FF);
    for descriptor_address in [
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0030,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0044,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0058,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_006C,
    ] {
        assert_eq!(machine.memory_map.read_u8(descriptor_address).unwrap(), 0x0A);
        assert_eq!(machine.memory_map.read_u8(descriptor_address + 1).unwrap(), 0x02);
    }
    assert_eq!(
        read_word(&machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_hardware_setup_primes_runtime_flags_and_io_before_mode_branch_selection() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_hardware_setup_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_hardware_setup_startup_state(&mut machine);

    let reached_hardware_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_hardware_setup_block_end);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IE_OFFSET) & 0x0001, 0x0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS), 0x0008);
    assert_eq!(read_halfword(&machine, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS), 0x7FFF);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS), 0xFFFF_FFFF);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS), 0xFFFF);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 2), 0xFFFF);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & 0x08,
        0x08
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_non_mode_two_startup_branch_allocates_primary_state_and_reaches_shared_startup_loop() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_allocator_return_stub_to_rom_address(&mut rom_bytes, OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_hardware_setup_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_branch_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_hardware_setup_startup_state(&mut machine);

    let reached_shared_startup_loop_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS)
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
    assert_eq!(
        read_word(&machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0001);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(3).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_no_pending_dma(&machine);
}
