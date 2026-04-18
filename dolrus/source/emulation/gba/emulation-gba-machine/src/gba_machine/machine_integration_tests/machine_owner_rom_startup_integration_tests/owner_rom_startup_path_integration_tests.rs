use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use self::owner_rom_startup_path_rom_builder::{
    build_initialized_owner_rom_startup_entry_rom_bytes, build_loaded_program_entry_owner_rom_rom_bytes,
    build_owner_rom_startup_entry_reload_rom_bytes_with_real_flag_service_and_live_loop_front,
    build_owner_rom_startup_entry_reload_rom_bytes_with_real_flag_service_live_loop_front_and_eeprom_signature,
};
use super::super::super::GbaMachine;
use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword, read_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER,
    OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS,
    OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS,
    OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS,
    OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
    OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS,
    OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS, OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS,
    OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER,
    OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS,
};
use super::owner_rom_startup_machine_state_support::{
    initialize_owner_rom_follow_on_startup_state, initialize_owner_rom_hardware_setup_startup_state, seed_owner_rom_hardware_setup_memory_state,
    stage_owner_rom_no_bios_irq_handler_callback_thunk, step_machine_until_current_instruction_address,
};
use super::owner_rom_startup_rom_support::{
    build_owner_rom_test_cartridge, copy_owner_rom_blank_save_init_function_bytes, copy_owner_rom_startup_follow_on_bytes,
    copy_owner_rom_startup_hardware_setup_bytes, copy_owner_rom_startup_mode_branch_bytes, copy_owner_rom_startup_prologue_continuation_bytes,
    copy_owner_rom_startup_prologue_function_bytes, write_allocator_return_stub_to_rom, write_allocator_return_stub_to_rom_address,
    write_owner_rom_common_startup_scaffolding, write_owner_rom_follow_on_return_stubs, write_owner_rom_hardware_setup_return_stubs,
    write_owner_rom_mode_branch_return_stubs, write_owner_rom_mode_query_stub_to_rom,
};
use crate::GbaMachineBootPath;

mod owner_rom_startup_path_entry_progression_integration_tests;
mod owner_rom_startup_path_iteration_return_integration_tests;
#[path = "owner_rom_startup_path_real_entry_machine_builder.rs"]
mod owner_rom_startup_path_real_entry_machine_builder;
#[path = "owner_rom_startup_path_rom_builder.rs"]
mod owner_rom_startup_path_rom_builder;
mod owner_rom_startup_path_second_iteration_reentry_integration_tests;
#[path = "owner_rom_startup_path_integration_tests/owner_rom_startup_path_stop_wake_integration_tests/owner_rom_startup_path_stop_wake_loop_front_handoff_integration_tests.rs"]
mod owner_rom_startup_path_stop_wake_loop_front_handoff_integration_tests;
#[path = "owner_rom_startup_path_integration_tests/owner_rom_startup_path_stop_wake_integration_tests/owner_rom_startup_path_stop_wake_prefetch_alignment_integration_tests.rs"]
mod owner_rom_startup_path_stop_wake_prefetch_alignment_integration_tests;
#[path = "owner_rom_startup_path_integration_tests/owner_rom_startup_path_stop_wake_integration_tests/owner_rom_startup_path_stop_wake_reentry_integration_tests.rs"]
mod owner_rom_startup_path_stop_wake_reentry_integration_tests;
#[path = "owner_rom_startup_path_integration_tests/owner_rom_startup_path_stop_wake_integration_tests/owner_rom_startup_path_stop_wake_resume_integration_tests.rs"]
mod owner_rom_startup_path_stop_wake_resume_integration_tests;
#[path = "owner_rom_startup_path_integration_tests/owner_rom_startup_path_stop_wake_integration_tests/owner_rom_startup_path_stop_wake_resume_test_support.rs"]
mod owner_rom_startup_path_stop_wake_resume_test_support;
#[path = "owner_rom_startup_path_integration_tests/owner_rom_startup_path_stop_wake_integration_tests/owner_rom_startup_path_stop_wake_test_support.rs"]
mod owner_rom_startup_path_stop_wake_test_support;

fn build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers() -> GbaMachine {
    build_initialized_owner_rom_startup_entry_machine_internal(false, false)
}

fn build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes() -> GbaMachine {
    build_initialized_owner_rom_startup_entry_machine_internal(false, true)
}

fn build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_staged_no_bios_irq_handler() -> GbaMachine {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_internal(false, false);
    stage_owner_rom_no_bios_irq_handler_callback_thunk(&mut machine);
    machine
}

fn build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_producer_and_callback_helpers() -> GbaMachine {
    build_initialized_owner_rom_startup_entry_machine_internal(true, false)
}

fn build_loaded_program_entry_owner_rom_machine_with_real_shared_loop_helpers_and_seeded_hardware_setup_state(include_eeprom_media: bool) -> GbaMachine {
    const EEPROM_SAVE_BYTE_COUNT: usize = 0x0000_0200;

    let mut machine = GbaMachine::new().unwrap();
    let rom_bytes = build_loaded_program_entry_owner_rom_rom_bytes(include_eeprom_media);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    if include_eeprom_media {
        machine
            .load_cartridge_save_bytes(&vec![0xFF; EEPROM_SAVE_BYTE_COUNT])
            .unwrap();
    }

    let boot_path = machine.initialize_loaded_program_entry().unwrap();
    assert_eq!(boot_path, GbaMachineBootPath::SkipBios);

    seed_owner_rom_hardware_setup_memory_state(&mut machine);
    machine
}

fn build_initialized_owner_rom_startup_entry_machine_internal(
    include_real_shared_loop_prepare_producer_helper: bool,
    include_real_flag_service_bytes: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let rom_bytes = build_initialized_owner_rom_startup_entry_rom_bytes(include_real_shared_loop_prepare_producer_helper, include_real_flag_service_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_hardware_setup_startup_state(&mut machine);
    machine
}

fn reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_and_live_loop_front_bytes(machine: &mut GbaMachine) {
    let rom_bytes = build_owner_rom_startup_entry_reload_rom_bytes_with_real_flag_service_and_live_loop_front();

    machine
        .replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(&rom_bytes)
        .unwrap();
}

fn reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_live_loop_front_bytes_and_eeprom_signature(machine: &mut GbaMachine) {
    let rom_bytes = build_owner_rom_startup_entry_reload_rom_bytes_with_real_flag_service_live_loop_front_and_eeprom_signature();

    machine
        .replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(&rom_bytes)
        .unwrap();
}
