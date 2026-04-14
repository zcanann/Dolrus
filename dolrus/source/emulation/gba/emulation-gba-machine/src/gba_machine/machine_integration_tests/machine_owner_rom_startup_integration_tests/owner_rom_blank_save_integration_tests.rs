use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::{GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};
use std::sync::{Mutex, MutexGuard, OnceLock};

use super::super::super::GbaMachine;
use super::super::machine_test_support::{assert_no_pending_dma, read_io_halfword, read_word, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, OWNER_ROM_ALLOCATOR_POINTER_STRIDE, OWNER_ROM_ALLOCATOR_STUB_ADDRESS, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS,
    OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS,
    OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT, OWNER_ROM_FREE_METADATA_ADDRESS, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT,
    OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD,
    OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD, OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS, OWNER_ROM_RETURN_SENTINEL_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS,
    OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT, OWNER_ROM_STACK_POINTER, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS, OWNER_ROM_STARTUP_STACK_POINTER,
};
use super::owner_rom_startup_machine_state_support::{
    initialize_allocator_stub_state, initialize_owner_rom_blank_save_entry, initialize_owner_rom_startup_entry, step_machine_until_current_instruction_address,
    step_machine_until_current_instruction_address_with_previous_address, step_machine_until_register_value_with_previous_and_current_instruction_addresses,
    step_machine_until_stack_pointer_with_previous_and_current_instruction_addresses,
};
use super::owner_rom_startup_rom_support::{
    build_owner_rom_test_cartridge, copy_owner_rom_blank_save_init_function_bytes, copy_owner_rom_startup_prologue_continuation_bytes,
    copy_owner_rom_startup_prologue_function_bytes, write_allocator_return_stub_to_rom, write_owner_rom_common_blank_save_scaffolding,
    write_owner_rom_common_startup_scaffolding,
};

const OWNER_ROM_POST_BLANK_SAVE_RETURN_CONTINUATION_ENTRY_ADDRESS: u32 = 0x0801_7AF0;
const OWNER_ROM_BLANK_SAVE_PROLOGUE_PUSH_COMPLETE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 2;
const OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER: u32 = OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER - 0x10;
const OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER: u32 = OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER - 0x10;
const OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_SOURCE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER;
const OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CALL_BRANCH_COMPLETE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x2E;
const OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_RETURN_STUB_ADDRESS: u32 = OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2;
const OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CONTROL: u32 = 0x0500_0000 | OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT;
const OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x31;
const OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_CONTINUATION_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x30;
const OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER;
const OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_SECOND_WORD: u32 = b'R' as u32;
const OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CALL_BRANCH_COMPLETE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x64;
const OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CONTROL: u32 = 0x0500_0000 | OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT;
const OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x67;
const OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_CONTINUATION_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x66;
const OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_WRITE_COMPLETE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x7E;
const OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_FINAL_TAG_BYTE_WRITE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x7C;
const OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_REGISTER_RESTORE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x88;
const OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_BRANCH_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 0x8A;
const OWNER_ROM_BLANK_SAVE_RESTORED_THUMB_RETURN_TARGET_ADDRESS: u32 = OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS + 2;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_DESCRIPTOR_LITERAL_ADDRESS: u32 = 0x081D_D790;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_BRANCH_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 0x0A;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 0x0C;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_LINK_REGISTER: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS | 1;
const OWNER_ROM_POST_BLANK_SAVE_RUNTIME_TABLE_PRIMARY_ALLOCATION_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 4;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS: u32 = OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_WORD_COUNT: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT / 4;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CONTROL: u32 = 0x0500_0000 | OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_WORD_COUNT;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CALL_BRANCH_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 0x1A;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_HELPER_RETURN_STUB_ADDRESS: u32 = OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 0x1C;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_LINK_REGISTER: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS | 1;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 0x26;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_CHUNK_COMPLETE_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 0x66;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_BACK_BRANCH_ADDRESS: u32 = OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 0x6C;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_CHUNK_BYTE_COUNT: u32 = 0x0000_0080;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_COUNTER_INITIAL_VALUE: u32 = 0x0000_0100;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_COUNTER_AFTER_FIRST_CHUNK: u32 = 0x0000_00F0;
const OWNER_ROM_ALLOCATOR_STUB_RETURN_BRANCH_ADDRESS: u32 = OWNER_ROM_ALLOCATOR_STUB_ADDRESS + 10;
const OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_PUSH_ADDRESS: u32 = OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 2;
const OWNER_ROM_STARTUP_PROLOGUE_CALLEE_SAVE_PUSH_ADDRESS: u32 = OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 8;
const OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_COMPLETE_ADDRESS: u32 = OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 0x0A;
const OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_ADDRESS: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER - 0x10;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD_ADDRESS: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_ADDRESS + 8;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_ADDRESS + 0x0C;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD: u32 = 0x0003_F379;

fn owner_rom_blank_save_test_lock() -> MutexGuard<'static, ()> {
    static OWNER_ROM_BLANK_SAVE_TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

    OWNER_ROM_BLANK_SAVE_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap()
}

#[test]
fn owner_rom_blank_save_initialization_brands_free_metadata_and_clears_the_expected_regions() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_blank_save_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS, 0x1122_3344);
    write_word(&mut machine, first_zero_fill_end_address - 4, 0x5566_7788);
    write_word(&mut machine, first_zero_fill_end_address, 0x99AA_BBCC);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xA5A5_5A5A);
    write_word(&mut machine, second_zero_fill_end_address, 0x1357_9BDF);
    initialize_owner_rom_blank_save_entry(&mut machine);

    let reached_return_sentinel = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 16_384);

    assert!(reached_return_sentinel);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), OWNER_ROM_STACK_POINTER);
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);
    assert_eq!(read_word(&machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address), 0x1357_9BDF);
    assert_eq!(read_word(&machine, OWNER_ROM_FREE_METADATA_ADDRESS - 4), 0x0000_5C29);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS)
            .unwrap(),
        b'F'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 1)
            .unwrap(),
        b'R'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 2)
            .unwrap(),
        b'E'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 3)
            .unwrap(),
        b'E'
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_reaches_blank_save_init_and_returns_with_expected_mmio_and_memory_state() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS, 0x1122_3344);
    write_word(&mut machine, first_zero_fill_end_address - 4, 0x5566_7788);
    write_word(&mut machine, first_zero_fill_end_address, 0x99AA_BBCC);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xA5A5_5A5A);
    write_word(&mut machine, second_zero_fill_end_address, 0x1357_9BDF);
    machine.memory_map.write_u8(0x0203_FFFF, 0x00).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_init_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, 65_536);

    assert!(reached_blank_save_init_return);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x0000);
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);
    assert_eq!(read_word(&machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address), 0x1357_9BDF);
    assert_eq!(read_word(&machine, OWNER_ROM_FREE_METADATA_ADDRESS - 4), 0x0000_5C29);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS)
            .unwrap(),
        b'F'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 1)
            .unwrap(),
        b'R'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 2)
            .unwrap(),
        b'E'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 3)
            .unwrap(),
        b'E'
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_allocates_the_shallow_startup_stack_frame_in_the_prologue_before_any_blank_save_or_runtime_setup_logic_runs() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_PUSH_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER - 0x14
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_CALLEE_SAVE_PUSH_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER - 0x1C
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_COMPLETE_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_has_already_dropped_to_the_shallower_stack_by_blank_save_return_and_keeps_it_into_the_immediate_continuation() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER
    );

    let reached_blank_save_init_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, 65_536);

    assert!(reached_blank_save_init_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );

    let reached_prologue_continuation_entry =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_RETURN_CONTINUATION_ENTRY_ADDRESS, 8);

    assert!(reached_prologue_continuation_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_RETURN_CONTINUATION_ENTRY_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_has_already_dropped_to_the_shallower_stack_by_blank_save_entry_before_blank_save_executes() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER
    );

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_has_already_dropped_to_the_shallower_stack_by_the_immediate_pre_branch_call_site_before_blank_save_entry() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_pre_blank_save_call_site = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS, 65_536);

    assert!(reached_pre_blank_save_call_site);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_first_reaches_the_shallow_stack_surface_immediately_after_the_callee_save_push_in_the_startup_prologue() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let shallow_stack_transition =
        step_machine_until_stack_pointer_with_previous_and_current_instruction_addresses(&mut machine, OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER, 65_536);

    assert_eq!(
        shallow_stack_transition,
        Some((
            Some(OWNER_ROM_STARTUP_PROLOGUE_CALLEE_SAVE_PUSH_ADDRESS),
            Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_COMPLETE_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_COMPLETE_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_reaches_blank_save_entry_from_a_single_immediate_pre_branch_call_site() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let previous_instruction_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert_eq!(previous_instruction_address, Some(OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS));
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_preserves_the_pre_blank_save_working_register_surface_into_blank_save_entry_while_setting_the_observed_thumb_branch_link_surface()
 {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_pre_blank_save_call_site = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS, 65_536);

    assert!(reached_pre_blank_save_call_site);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS)
    );

    let pre_blank_save_working_registers: [u32; 13] = std::array::from_fn(|general_register_index| {
        machine
            .arm7tdmi_register_file()
            .read_register(general_register_index)
            .unwrap()
    });
    let pre_blank_save_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    let blank_save_entry_working_registers: [u32; 13] = std::array::from_fn(|general_register_index| {
        machine
            .arm7tdmi_register_file()
            .read_register(general_register_index)
            .unwrap()
    });

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );
    assert_eq!(blank_save_entry_working_registers, pre_blank_save_working_registers);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        pre_blank_save_stack_pointer
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS + 3
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_prologue_immediately_saves_the_incoming_thumb_link_surface_before_the_first_internal_cpu_set_call() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );

    let blank_save_entry_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();
    let blank_save_entry_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_PROLOGUE_PUSH_COMPLETE_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        blank_save_entry_link_register
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        blank_save_entry_link_register
    );
    assert_eq!(blank_save_entry_stack_pointer, OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER);

    let first_internal_cpu_set_call_surface = step_machine_until_register_value_with_previous_and_current_instruction_addresses(
        &mut machine,
        ARM_LINK_REGISTER_INDEX,
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_ADDRESS,
        256,
    );

    assert_eq!(
        first_internal_cpu_set_call_surface,
        Some((
            Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CALL_BRANCH_COMPLETE_ADDRESS),
            Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_ADDRESS
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_first_blank_save_cpu_set_zero_fills_the_first_region_and_returns_to_blank_save_while_preserving_the_saved_caller_surface()
{
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS, 0x1122_3344);
    write_word(&mut machine, first_zero_fill_end_address - 4, 0x5566_7788);
    write_word(&mut machine, first_zero_fill_end_address, 0x99AA_BBCC);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xA5A5_5A5A);
    write_word(&mut machine, second_zero_fill_end_address, 0x1357_9BDF);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    machine.execute_next_arm7tdmi_instruction().unwrap();

    let saved_caller_link_surface = read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C);
    let reached_first_cpu_set_helper = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 256);

    assert!(reached_first_cpu_set_helper);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_SOURCE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CONTROL
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_RETURN_STUB_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    let expected_first_cpu_set_summary = format!(
        "CpuSet(src=0x{OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_SOURCE_ADDRESS:08X},dst=0x{OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS:08X},ctrl=0x{OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CONTROL:08X})"
    );
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == expected_first_cpu_set_summary
            })
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_ADDRESS
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_second_blank_save_cpu_set_zero_fills_the_second_region_and_returns_to_blank_save_while_preserving_the_saved_caller_surface()
 {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS, 0x1122_3344);
    write_word(&mut machine, first_zero_fill_end_address - 4, 0x5566_7788);
    write_word(&mut machine, first_zero_fill_end_address, 0x99AA_BBCC);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xA5A5_5A5A);
    write_word(&mut machine, second_zero_fill_end_address, 0x1357_9BDF);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    machine.execute_next_arm7tdmi_instruction().unwrap();

    let saved_caller_link_surface = read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C);

    let reached_first_cpu_set_return_continuation =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_CONTINUATION_ADDRESS, 256);

    assert!(reached_first_cpu_set_return_continuation);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);

    let second_internal_cpu_set_call_surface = step_machine_until_register_value_with_previous_and_current_instruction_addresses(
        &mut machine,
        ARM_LINK_REGISTER_INDEX,
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_ADDRESS,
        256,
    );

    assert_eq!(
        second_internal_cpu_set_call_surface,
        Some((
            Some(OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CALL_BRANCH_COMPLETE_ADDRESS),
            Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CONTROL
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(read_word(&machine, OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS), 0);
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS + 4),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_SECOND_WORD
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_RETURN_STUB_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);
    assert_eq!(read_word(&machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address), 0x1357_9BDF);

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    let expected_second_cpu_set_summary = format!(
        "CpuSet(src=0x{OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS:08X},dst=0x{OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS:08X},ctrl=0x{OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CONTROL:08X})"
    );
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == expected_second_cpu_set_summary
            })
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_ADDRESS
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_brands_the_post_blank_save_allocation_header_immediately_after_the_second_cpu_set_returns() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + 4, 0xA5A5_5A5A);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x5566_7788);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xCAFEBABE);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    machine.execute_next_arm7tdmi_instruction().unwrap();

    let saved_caller_link_surface = read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C);
    let completed_allocation_header_write_block = step_machine_until_current_instruction_address_with_previous_address(
        &mut machine,
        OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_WRITE_COMPLETE_ADDRESS,
        512,
    );

    assert_eq!(
        completed_allocation_header_write_block,
        Some(OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_FINAL_TAG_BYTE_WRITE_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_WRITE_COMPLETE_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_ADDRESS + 4), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS)
            .unwrap(),
        b'F'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS + 1)
            .unwrap(),
        b'R'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS + 2)
            .unwrap(),
        b'E'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS + 3)
            .unwrap(),
        b'E'
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0x0000_0000);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_epilogue_restores_the_prologue_saved_thumb_link_surface_into_r0_before_branching_back_to_the_startup_return_site()
 {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);

    let blank_save_entry_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    let restored_return_register_surface =
        step_machine_until_register_value_with_previous_and_current_instruction_addresses(&mut machine, 0, blank_save_entry_link_register, 65_536);

    assert_eq!(
        restored_return_register_surface,
        Some((
            Some(OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_REGISTER_RESTORE_ADDRESS),
            Some(OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_BRANCH_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_BRANCH_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), blank_save_entry_link_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_RESTORED_THUMB_RETURN_TARGET_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_return_target_immediately_replaces_the_restored_r0_return_surface_with_the_follow_on_allocation_size_constant()
{
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);

    let blank_save_entry_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    let reached_restored_thumb_return_target =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_RESTORED_THUMB_RETURN_TARGET_ADDRESS, 65_536);

    assert!(reached_restored_thumb_return_target);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_RESTORED_THUMB_RETURN_TARGET_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), blank_save_entry_link_register);

    let preserved_register_1 = machine.arm7tdmi_register_file().read_register(1).unwrap();
    let preserved_register_2 = machine.arm7tdmi_register_file().read_register(2).unwrap();
    let preserved_register_3 = machine.arm7tdmi_register_file().read_register(3).unwrap();
    let preserved_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let preserved_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_0080);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), preserved_register_1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), preserved_register_2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), preserved_register_3);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        preserved_stack_pointer
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        preserved_link_register
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_first_allocator_call_receives_the_shifted_size_and_returns_the_allocated_block_to_the_immediate_post_call_continuation() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    initialize_owner_rom_startup_entry(&mut machine);

    let allocator_call_entry_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_ALLOCATOR_STUB_ADDRESS, 65_536);

    assert_eq!(
        allocator_call_entry_previous_address,
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_BRANCH_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_ALLOCATOR_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0001);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_DESCRIPTOR_LITERAL_ADDRESS
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );

    let allocator_return_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS, 32);

    assert_eq!(allocator_return_previous_address, Some(OWNER_ROM_ALLOCATOR_STUB_RETURN_BRANCH_ADDRESS));
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_immediately_stashes_the_first_allocated_block_pointer_and_zero_fills_it_through_the_next_cpu_set_handoff() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let allocated_block_end_address = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT;

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(
        &mut machine,
        OWNER_ROM_POST_BLANK_SAVE_RUNTIME_TABLE_PRIMARY_ALLOCATION_POINTER_SLOT_ADDRESS,
        0xDEAD_BEEF,
    );
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS, 0xA5A5_5A5A);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(&mut machine, allocated_block_end_address - 4, 0x5566_7788);
    write_word(&mut machine, allocated_block_end_address, 0x99AA_BBCC);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_allocator_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS, 65_536);

    assert!(reached_allocator_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS)
    );

    let zero_fill_call_entry_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 32);

    assert_eq!(
        zero_fill_call_entry_previous_address,
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CALL_BRANCH_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CONTROL
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_RUNTIME_TABLE_PRIMARY_ALLOCATION_POINTER_SLOT_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0x0000_0000);
    assert_eq!(read_word(&machine, allocated_block_end_address - 4), 0x0000_0000);

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_HELPER_RETURN_STUB_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0x0000_0000);
    assert_eq!(read_word(&machine, allocated_block_end_address - 4), 0x0000_0000);

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    let expected_zero_fill_summary = format!(
        "CpuSet(src=0x{OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS:08X},dst=0x{OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER:08X},ctrl=0x{OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CONTROL:08X})"
    );
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == expected_zero_fill_summary
            })
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_RUNTIME_TABLE_PRIMARY_ALLOCATION_POINTER_SLOT_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_seeds_the_runtime_transfer_table_fill_loop_and_advances_cleanly_to_the_second_chunk() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_chunk_end_address = OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_CHUNK_BYTE_COUNT;
    let first_chunk_last_pair_first_word_address = first_chunk_end_address - 8;
    let first_chunk_last_pair_second_word_address = first_chunk_end_address - 4;

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_zero_fill_return_continuation =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS, 65_536);

    assert!(reached_zero_fill_return_continuation);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS)
    );
    write_word(&mut machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4, 0xA5A5_5A5A);
    write_word(&mut machine, first_chunk_last_pair_first_word_address, 0x5566_7788);
    write_word(&mut machine, first_chunk_last_pair_second_word_address, 0x99AA_BBCC);
    write_word(&mut machine, first_chunk_end_address, 0xCAFEBABE);

    let reached_table_fill_loop_entry =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS, 16);

    assert!(reached_table_fill_loop_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(6).unwrap(),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(7).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_COUNTER_INITIAL_VALUE
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0xDEAD_BEEF);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0xA5A5_5A5A);
    assert_eq!(read_word(&machine, first_chunk_end_address), 0xCAFEBABE);

    let reached_first_chunk_complete =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_CHUNK_COMPLETE_ADDRESS, 64);

    assert!(reached_first_chunk_complete);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_CHUNK_COMPLETE_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(
        read_word(&machine, first_chunk_last_pair_first_word_address),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, first_chunk_last_pair_second_word_address),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(read_word(&machine, first_chunk_end_address), 0xCAFEBABE);

    let second_chunk_loop_entry_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS, 8);

    assert_eq!(
        second_chunk_loop_entry_previous_address,
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_BACK_BRANCH_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(6).unwrap(),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_CHUNK_BYTE_COUNT
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(7).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_COUNTER_AFTER_FIRST_CHUNK
    );
    assert_eq!(read_word(&machine, first_chunk_end_address), 0xCAFEBABE);
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_allocates_zero_fills_and_initializes_runtime_tables_before_follow_on_calls() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let allocated_block_end_address = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT;

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(&mut machine, allocated_block_end_address - 4, 0x5566_7788);
    write_word(&mut machine, allocated_block_end_address, 0x99AA_BBCC);
    machine.memory_map.write_u8(0x0203_FFFF, 0x00).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_post_blank_save_startup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, 131_072);

    assert!(reached_post_blank_save_startup_block_end);
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0);
    assert_eq!(read_word(&machine, allocated_block_end_address - 4), 0);

    let final_runtime_table_write_pointer = machine.arm7tdmi_register_file().read_register(6).unwrap();
    let runtime_table_base_address = final_runtime_table_write_pointer - 0x0000_0880;
    let runtime_table_fill_region_start_address = runtime_table_base_address + 0x0000_0080;
    let runtime_table_fill_region_end_address = runtime_table_fill_region_start_address + 0x0000_0800;

    assert_eq!(
        read_word(&machine, runtime_table_base_address + 4),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_start_address),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_start_address + 4),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_end_address - 8),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_end_address - 4),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == "CpuSet(src=0x03007FDC,dst=0x02000C90,ctrl=0x05000200)"
            })
    );
    assert_no_pending_dma(&machine);
}
