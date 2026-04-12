use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::{
    GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET,
    GBA_IO_REGISTER_WAITCNT_OFFSET,
};

use super::super::GbaMachine;
use super::machine_test_support::{
    assert_no_pending_dma, build_test_cartridge_rom, copy_bytes_to_rom, read_halfword, read_io_halfword, read_word, write_halfword,
    write_halfword_bytes_to_rom, write_word, write_word_bytes_to_rom,
};

const OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS: u32 = 0x0801_7A00;
const OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS: u32 = 0x0801_8BC0;
const OWNER_ROM_ALLOCATOR_STUB_ADDRESS: u32 = 0x0801_8DB4;
const OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS: u32 = 0x0801_8DEC;
const OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS: u32 = 0x0300_7CD0;
const OWNER_ROM_ALLOCATOR_POINTER_STRIDE: u32 = 0x0000_1000;
const OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS: u32 = 0x081D_A69C;
const OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS: u32 = 0x081D_A6AC;
const OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS: u32 = 0x0819_9498;
const OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS: u32 = 0x0819_9424;
const OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS: u32 = 0x0819_A138;
const OWNER_ROM_MODE_QUERY_STUB_ADDRESS: u32 = 0x0812_33B4;
const OWNER_ROM_FIRST_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_8E24;
const OWNER_ROM_SECOND_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_97E0;
const OWNER_ROM_THIRD_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_9940;
const OWNER_ROM_FOURTH_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_8170;
const OWNER_ROM_FIFTH_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_87A8;
const OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_7E34;
const OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS: u32 = 0x0801_8920;
const OWNER_ROM_MODE_TWO_CLEAR_STATUS_INIT_STUB_ADDRESS: u32 = 0x0805_3CB4;
const OWNER_ROM_MODE_TWO_SET_STATUS_INIT_STUB_ADDRESS: u32 = 0x0805_5A00;
const OWNER_ROM_NON_MODE_TWO_STARTUP_INIT_STUB_ADDRESS: u32 = 0x0801_A354;
const OWNER_ROM_FREE_TAG_ADDRESS: u32 = 0x081D_D7C8;
const OWNER_ROM_RETURN_SENTINEL_ADDRESS: u32 = 0x081D_D7D0;
const OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS: u32 = 0x0801_7AEA;
const OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS: u32 = 0x0801_7B58;
const OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS: u32 = 0x0801_7C44;
const OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS: u32 = 0x0801_7CD6;
const OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS: u32 = 0x0801_7E1C;
const OWNER_ROM_STARTUP_MODE_BRANCH_BLOCK_END_ADDRESS: u32 = 0x0801_7E34;
const OWNER_ROM_STACK_POINTER: u32 = 0x0300_7CE0;
const OWNER_ROM_STARTUP_STACK_POINTER: u32 = 0x0300_7FFC;
const OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS: u32 = 0x0800_00F4;
const OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS: u32 = 0x0300_7A00;
const OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS: u32 = 0x0300_1BD8;
const OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT: u32 = 0x0000_170A;
const OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS: u32 = 0x0200_0C80;
const OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT: u32 = 0x0000_FCDE;
const OWNER_ROM_FREE_METADATA_ADDRESS: u32 = 0x0300_1BE4;
const OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_END_ADDRESS: u32 = 0x0801_7AF0;
const OWNER_ROM_STARTUP_PROLOGUE_CONTINUATION_END_ADDRESS: u32 = OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS;
const OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_START_ADDRESS: u32 = 0x0801_7D24;
const OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_END_ADDRESS: u32 = 0x0801_7D7C;
const OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_END_ADDRESS: u32 = 0x0801_7D90;
const OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_BYTE_COUNT: usize =
    (OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_END_ADDRESS - OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS) as usize;
const OWNER_ROM_STARTUP_PROLOGUE_CONTINUATION_BYTE_COUNT: usize =
    (OWNER_ROM_STARTUP_PROLOGUE_CONTINUATION_END_ADDRESS - OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_END_ADDRESS) as usize;
const OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_BYTE_COUNT: usize =
    (OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_END_ADDRESS - OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_START_ADDRESS) as usize;
const OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_BYTE_COUNT: usize =
    (OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_END_ADDRESS - OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_END_ADDRESS) as usize;
const OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_BYTE_COUNT: usize = 0x00A8;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER: u32 = 0x0200_0C90;
const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT: u32 = 0x0000_0800;
const OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
const OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER: u32 = OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
const OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER: u32 = OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
const OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER: u32 = OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
const OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER: u32 = OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD: u32 = 0x0000_0200;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD: u32 = 0x0000_0000;
const OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS: u32 = 0x0300_034C;
const OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0078;
const OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0030;
const OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0044;
const OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0058;
const OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_006C;
const OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0880;
const OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0884;
const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_088A;
const OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08C8;
const OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08CC;
const OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08D0;
const OWNER_ROM_STARTUP_FLAG_BASE_ADDRESS: u32 = 0x0203_FFF8;
const OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS: u32 = OWNER_ROM_STARTUP_FLAG_BASE_ADDRESS + 6;
const OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS: u32 = OWNER_ROM_STARTUP_FLAG_BASE_ADDRESS + 7;
const OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS: u32 = 0x0200_0004;
const OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS: u32 = 0x0200_0080;
const OWNER_ROM_IO_BASE_ADDRESS: u32 = 0x0400_0000;
const OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS: u32 = 0x081D_D7C0;
const OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS: u32 = 0x0801_B035;

#[test]
fn owner_rom_follow_on_startup_configures_runtime_tables_and_allocates_follow_on_state_before_hardware_setup() {
    let mut machine = GbaMachine::new().unwrap();
    let rom_byte_count = (OWNER_ROM_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize;
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 0xDF01);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(&mut rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(&mut rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(&mut machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(&mut machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(&mut machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, 0x0000);
    for descriptor_address in [
        OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS,
    ] {
        machine.memory_map.write_u8(descriptor_address, 0xFF).unwrap();
        machine
            .memory_map
            .write_u8(descriptor_address + 1, 0xFF)
            .unwrap();
    }
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(
        &mut machine,
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT - 4,
        0x5566_7788,
    );
    machine.memory_map.write_u8(0x0203_FFFF, 0x00).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STARTUP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 4)
        })
        .unwrap();

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0080
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS), 0x03FF);
    for descriptor_address in [
        OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS,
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
    let rom_byte_count = (OWNER_ROM_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize;
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FIRST_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SECOND_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_THIRD_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FOURTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FIFTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 0xDF01);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(&mut rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(&mut rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(&mut machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(&mut machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(&mut machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, 0x0000);
    write_word(&mut machine, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS, 0);
    write_halfword(&mut machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET), 0);
    write_halfword(&mut machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET), 0);
    write_halfword(&mut machine, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, 0xFF)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, 0x00)
        .unwrap();
    for descriptor_address in [
        OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS,
    ] {
        machine.memory_map.write_u8(descriptor_address, 0xFF).unwrap();
        machine
            .memory_map
            .write_u8(descriptor_address + 1, 0xFF)
            .unwrap();
    }
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(
        &mut machine,
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT - 4,
        0x5566_7788,
    );
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STARTUP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 4)
        })
        .unwrap();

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
    let rom_byte_count = (OWNER_ROM_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize;
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_allocator_return_stub_to_rom_address(&mut rom_bytes, OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FIRST_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SECOND_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_THIRD_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FOURTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_FIFTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_MODE_TWO_CLEAR_STATUS_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_MODE_TWO_SET_STATUS_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_NON_MODE_TWO_STARTUP_INIT_STUB_ADDRESS);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 0xDF01);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(&mut rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(&mut rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(&mut machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(&mut machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(&mut machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, 0x0000);
    write_word(&mut machine, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS, 0);
    write_halfword(&mut machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET), 0);
    write_halfword(&mut machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET), 0);
    write_halfword(&mut machine, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, 0xFF)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, 0x00)
        .unwrap();
    for descriptor_address in [
        OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS,
    ] {
        machine.memory_map.write_u8(descriptor_address, 0xFF).unwrap();
        machine
            .memory_map
            .write_u8(descriptor_address + 1, 0xFF)
            .unwrap();
    }
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(
        &mut machine,
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT - 4,
        0x5566_7788,
    );
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STARTUP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 4)
        })
        .unwrap();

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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_allocates_zero_fills_and_initializes_runtime_tables_before_follow_on_calls() {
    let mut machine = GbaMachine::new().unwrap();
    let rom_byte_count = (OWNER_ROM_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize;
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let allocated_block_end_address = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT;

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 0xDF01);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(&mut rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(&mut rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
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
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STARTUP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 4)
        })
        .unwrap();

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

#[test]
fn owner_rom_post_soft_reset_startup_reaches_blank_save_init_and_returns_with_expected_mmio_and_memory_state() {
    let mut machine = GbaMachine::new().unwrap();
    let rom_byte_count = (OWNER_ROM_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize;
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 0xDF01);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(&mut rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(&mut rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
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
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STARTUP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 4)
        })
        .unwrap();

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
fn owner_rom_blank_save_initialization_brands_free_metadata_and_clears_the_expected_regions() {
    let mut machine = GbaMachine::new().unwrap();
    let rom_byte_count = (OWNER_ROM_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize;
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(&mut rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(&mut rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS, 0x1122_3344);
    write_word(&mut machine, first_zero_fill_end_address - 4, 0x5566_7788);
    write_word(&mut machine, first_zero_fill_end_address, 0x99AA_BBCC);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xA5A5_5A5A);
    write_word(&mut machine, second_zero_fill_end_address, 0x1357_9BDF);
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 4)
        })
        .unwrap();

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

fn copy_owner_rom_blank_save_init_function_bytes(rom_bytes: &mut [u8]) {
    let function_offset = (OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[function_offset..function_offset + OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_BYTE_COUNT].copy_from_slice(&OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_BYTES);
}

fn copy_owner_rom_startup_prologue_function_bytes(rom_bytes: &mut [u8]) {
    let function_offset = (OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[function_offset..function_offset + OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_BYTE_COUNT].copy_from_slice(&OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_BYTES);
    let literal_pool_offset = (OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_START_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[literal_pool_offset..literal_pool_offset + OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_BYTE_COUNT]
        .copy_from_slice(&OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_BYTES);
}

fn copy_owner_rom_startup_prologue_continuation_bytes(rom_bytes: &mut [u8]) {
    let continuation_offset = (OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_END_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[continuation_offset..continuation_offset + OWNER_ROM_STARTUP_PROLOGUE_CONTINUATION_BYTE_COUNT]
        .copy_from_slice(&OWNER_ROM_STARTUP_PROLOGUE_CONTINUATION_BYTES);
    let literal_pool_continuation_offset = (OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_END_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[literal_pool_continuation_offset..literal_pool_continuation_offset + OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_BYTE_COUNT]
        .copy_from_slice(&OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_BYTES);
}

fn copy_owner_rom_startup_follow_on_bytes(rom_bytes: &mut [u8]) {
    let follow_on_offset = (OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[follow_on_offset..follow_on_offset + OWNER_ROM_STARTUP_FOLLOW_ON_BYTE_COUNT].copy_from_slice(&OWNER_ROM_STARTUP_FOLLOW_ON_BYTES);
    let follow_on_literal_pool_offset = (OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_END_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[follow_on_literal_pool_offset..follow_on_literal_pool_offset + OWNER_ROM_STARTUP_FOLLOW_ON_LITERAL_POOL_BYTE_COUNT]
        .copy_from_slice(&OWNER_ROM_STARTUP_FOLLOW_ON_LITERAL_POOL_BYTES);
}

fn copy_owner_rom_startup_hardware_setup_bytes(rom_bytes: &mut [u8]) {
    let hardware_setup_offset = (OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[hardware_setup_offset..hardware_setup_offset + OWNER_ROM_STARTUP_HARDWARE_SETUP_BYTE_COUNT]
        .copy_from_slice(&OWNER_ROM_STARTUP_HARDWARE_SETUP_BYTES);
    let hardware_setup_literal_pool_offset = (OWNER_ROM_STARTUP_HARDWARE_SETUP_LITERAL_POOL_START_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[hardware_setup_literal_pool_offset..hardware_setup_literal_pool_offset + OWNER_ROM_STARTUP_HARDWARE_SETUP_LITERAL_POOL_BYTE_COUNT]
        .copy_from_slice(&OWNER_ROM_STARTUP_HARDWARE_SETUP_LITERAL_POOL_BYTES);
}

fn copy_owner_rom_startup_mode_branch_bytes(rom_bytes: &mut [u8]) {
    let mode_branch_offset = (OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[mode_branch_offset..mode_branch_offset + OWNER_ROM_STARTUP_MODE_BRANCH_BYTE_COUNT].copy_from_slice(&OWNER_ROM_STARTUP_MODE_BRANCH_BYTES);
}

fn write_allocator_return_stub_to_rom(rom_bytes: &mut [u8]) {
    write_allocator_return_stub_to_rom_address(rom_bytes, OWNER_ROM_ALLOCATOR_STUB_ADDRESS);
}

fn write_allocator_return_stub_to_rom_address(
    rom_bytes: &mut [u8],
    address: u32,
) {
    write_halfword_bytes_to_rom(rom_bytes, address, 0x4903);
    write_halfword_bytes_to_rom(rom_bytes, address + 2, 0x6808);
    write_halfword_bytes_to_rom(rom_bytes, address + 4, 0x4A03);
    write_halfword_bytes_to_rom(rom_bytes, address + 6, 0x1882);
    write_halfword_bytes_to_rom(rom_bytes, address + 8, 0x600A);
    write_halfword_bytes_to_rom(rom_bytes, address + 10, 0x4770);
    write_word_bytes_to_rom(rom_bytes, address + 16, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS);
    write_word_bytes_to_rom(rom_bytes, address + 20, OWNER_ROM_ALLOCATOR_POINTER_STRIDE);
}

fn write_owner_rom_return_stub_to_rom(
    rom_bytes: &mut [u8],
    address: u32,
) {
    write_halfword_bytes_to_rom(rom_bytes, address, 0x4770);
}

fn write_owner_rom_mode_query_stub_to_rom(rom_bytes: &mut [u8]) {
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_MODE_QUERY_STUB_ADDRESS, 0x2001);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_MODE_QUERY_STUB_ADDRESS + 2, 0x4770);
}

fn initialize_allocator_stub_state(
    machine: &mut GbaMachine,
    next_pointer: u32,
) {
    write_word(machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, next_pointer);
}

fn step_machine_until_current_instruction_address(
    machine: &mut GbaMachine,
    target_instruction_address: u32,
    max_instruction_count: usize,
) -> bool {
    for _instruction_index in 0..max_instruction_count {
        if machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address) {
            return true;
        }

        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address)
}

const OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_BYTES: [u8; OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_BYTE_COUNT] = [
    0x70, 0xB5, 0x4E, 0x46, 0x45, 0x46, 0x60, 0xB4, 0x82, 0xB0, 0x00, 0x20, 0x81, 0x46, 0x00, 0x90, 0x1E, 0x4C, 0x1F, 0x4D, 0x80, 0x21, 0x89, 0x00, 0x66, 0x18,
    0x2A, 0x68, 0x92, 0x1B, 0x52, 0x02, 0xD2, 0x0A, 0xA0, 0x20, 0xC0, 0x04, 0x02, 0x43, 0x68, 0x46, 0x21, 0x1C, 0xC1, 0xF1, 0x56, 0xFD, 0x48, 0x46, 0x20, 0x60,
    0x60, 0x60, 0x28, 0x68, 0x80, 0x1B, 0x01, 0x21, 0x08, 0x43, 0xA0, 0x60, 0x14, 0x48, 0x01, 0x78, 0x88, 0x46, 0x21, 0x73, 0x43, 0x78, 0x63, 0x73, 0x86, 0x78,
    0xA6, 0x73, 0xC5, 0x78, 0xE5, 0x73, 0x48, 0x46, 0x00, 0x90, 0x0F, 0x4C, 0x10, 0x4A, 0x68, 0x46, 0x21, 0x1C, 0x01, 0x93, 0xC1, 0xF1, 0x3B, 0xFD, 0x49, 0x46,
    0x21, 0x60, 0x61, 0x60, 0x0C, 0x48, 0xA0, 0x60, 0x0C, 0x48, 0x41, 0x46, 0x01, 0x70, 0x01, 0x9B, 0x43, 0x70, 0x86, 0x70, 0xC5, 0x70, 0x02, 0xB0, 0x18, 0xBC,
    0x98, 0x46, 0xA1, 0x46, 0x70, 0xBC, 0x01, 0xBC, 0x00, 0x47, 0xD8, 0x1B, 0x00, 0x03, 0xF4, 0x00, 0x00, 0x08, 0xC8, 0xD7, 0x1D, 0x08, 0x80, 0x0C, 0x00, 0x02,
    0xDE, 0xFC, 0x00, 0x05, 0x79, 0xF3, 0x03, 0x00, 0x8C, 0x0C, 0x00, 0x02,
];

const OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_BYTES: [u8; OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_BYTE_COUNT] = [
    0xF0, 0xB5, 0x4F, 0x46, 0x46, 0x46, 0xC0, 0xB4, 0x81, 0xB0, 0xC6, 0x4D, 0xC6, 0x48, 0x04, 0x1C, 0x2C, 0x80, 0xC6, 0x4F, 0xF9, 0x79, 0x03, 0x20, 0x08, 0x40,
    0x01, 0x28, 0x01, 0xD1, 0xC5, 0xF1, 0xA5, 0xFE, 0xC3, 0x49, 0x00, 0x20, 0x08, 0x80, 0xC2, 0x4A, 0x11, 0x88, 0xC2, 0x48, 0x08, 0x40, 0x10, 0x80, 0xFC, 0x20,
    0xC2, 0xF1, 0x3A, 0xFE, 0x2C, 0x80, 0x00, 0x21, 0x89, 0x46, 0x00, 0x91, 0xC0, 0x21, 0x89, 0x04, 0xBD, 0x48, 0x02, 0x68, 0xBD, 0x4B, 0xD2, 0x18, 0x52, 0x02,
    0xD2, 0x0A, 0xA0, 0x20, 0xC0, 0x04, 0x02, 0x43, 0x68, 0x46, 0xC2, 0xF1, 0x20, 0xFE, 0x4D, 0x46, 0x00, 0x95, 0x80, 0x24, 0xA4, 0x04, 0xB7, 0x4A, 0x68, 0x46,
    0x21, 0x1C, 0xC2, 0xF1, 0x17, 0xFE, 0xB6, 0x4E, 0xF9, 0x79, 0xC9, 0x09, 0xB5, 0x48, 0x33, 0x18, 0x03, 0x20, 0x01, 0x40, 0x49, 0x00, 0x1A, 0x78, 0x07, 0x20,
    0x40, 0x42, 0x10, 0x40, 0x08, 0x43, 0x18, 0x70, 0xB1, 0x49, 0x72, 0x18, 0x11, 0x78, 0x21, 0x20, 0x40, 0x42, 0x08, 0x40, 0x10, 0x70, 0xAE, 0x4A, 0x15, 0x80,
    0xAE, 0x49, 0x80, 0x23, 0x9B, 0x01, 0x18, 0x1C, 0x08, 0x80, 0x01, 0x20, 0x10, 0x80, 0x80, 0x21, 0xC9, 0x04, 0x80, 0x20, 0x08, 0x80, 0x20, 0x80, 0xA9, 0x4D,
    0xA8, 0x46, 0x00, 0x95, 0xA9, 0x4D, 0xA9, 0x4A, 0x68, 0x46, 0x29, 0x1C, 0xC2, 0xF1, 0xEB, 0xFD, 0xA8, 0x48, 0xA8, 0x4C, 0xC0, 0x22, 0x52, 0x00, 0x21, 0x1C,
    0xC2, 0xF1, 0xE4, 0xFD, 0xA6, 0x48, 0xA8, 0x60, 0xA6, 0x49, 0x70, 0x18, 0x42, 0x46, 0x02, 0x60, 0xA5, 0x48, 0x04, 0x60, 0x01, 0xF0, 0x6C, 0xF8, 0x80, 0x20,
    0x00, 0x01, 0xA3, 0x4A, 0x01, 0x21,
];

const OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_BYTES: [u8; OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_BYTE_COUNT] = [
    0x04, 0x02, 0x00, 0x04, 0x14, 0x40, 0x00, 0x00, 0xF8, 0xFF, 0x03, 0x02, 0x80, 0x00, 0x00, 0x04, 0x82, 0x00, 0x00, 0x04, 0xFF, 0xCC, 0x00, 0x00, 0xF4, 0x00,
    0x00, 0x08, 0x00, 0xFE, 0xFF, 0xFC, 0xFE, 0xFF, 0x00, 0x05, 0x4C, 0x03, 0x00, 0x03, 0x88, 0x08, 0x00, 0x00, 0x8A, 0x08, 0x00, 0x00, 0x08, 0x02, 0x00, 0x04,
    0x00, 0x02, 0x00, 0x04, 0x75, 0x8B, 0x01, 0x08, 0x14, 0x00, 0x00, 0x03, 0x0E, 0x00, 0x00, 0x05, 0x0C, 0x01, 0x00, 0x08, 0x4C, 0x00, 0x00, 0x03, 0x81, 0x80,
    0x01, 0x08, 0xC4, 0x08, 0x00, 0x00, 0xFC, 0x7F, 0x00, 0x03,
];

const OWNER_ROM_STARTUP_PROLOGUE_CONTINUATION_BYTES: [u8; OWNER_ROM_STARTUP_PROLOGUE_CONTINUATION_BYTE_COUNT] = [
    0x00, 0x23, 0x01, 0xF0, 0x5F, 0xF9, 0x01, 0x1C, 0x71, 0x60, 0x4B, 0x46, 0x00, 0x93, 0xA0, 0x4A, 0x68, 0x46, 0xC2, 0xF1, 0xCB, 0xFD, 0x80, 0x36, 0x80, 0x27,
    0x7F, 0x00, 0x9D, 0x48, 0x9E, 0x49, 0x30, 0x60, 0x71, 0x60, 0xB0, 0x60, 0xF1, 0x60, 0x30, 0x61, 0x71, 0x61, 0xB0, 0x61, 0xF1, 0x61, 0x30, 0x62, 0x71, 0x62,
    0xB0, 0x62, 0xF1, 0x62, 0x30, 0x63, 0x71, 0x63, 0xB0, 0x63, 0xF1, 0x63, 0x30, 0x64, 0x71, 0x64, 0xB0, 0x64, 0xF1, 0x64, 0x30, 0x65, 0x71, 0x65, 0xB0, 0x65,
    0xF1, 0x65, 0x30, 0x66, 0x71, 0x66, 0xB0, 0x66, 0xF1, 0x66, 0x30, 0x67, 0x71, 0x67, 0xB0, 0x67, 0xF1, 0x67, 0x80, 0x36, 0x10, 0x3F, 0x00, 0x2F, 0xDB, 0xD1,
];

const OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_BYTES: [u8; OWNER_ROM_STARTUP_PROLOGUE_LITERAL_POOL_CONTINUATION_BYTE_COUNT] = [
    0x90, 0xD7, 0x1D, 0x08, 0x00, 0x02, 0x00, 0x05, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x03, 0x00, 0x00,
];

const OWNER_ROM_STARTUP_FOLLOW_ON_BYTE_COUNT: usize =
    (OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS - OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS) as usize;
const OWNER_ROM_STARTUP_FOLLOW_ON_LITERAL_POOL_BYTE_COUNT: usize = 0x0034;

const OWNER_ROM_STARTUP_FOLLOW_ON_BYTES: [u8; OWNER_ROM_STARTUP_FOLLOW_ON_BYTE_COUNT] = [
    0x7B, 0x4C, 0x7C, 0x4D, 0x63, 0x19, 0x19, 0x78, 0x09, 0x20, 0x40, 0x42, 0x08, 0x40, 0x18, 0x70, 0x88, 0x20, 0x00, 0x01, 0x21, 0x18, 0x20, 0x1C, 0x80, 0x30,
    0x08, 0x60, 0x22, 0x1C, 0x78, 0x32, 0x10, 0x88, 0x84, 0x4D, 0x29, 0x1C, 0x08, 0x43, 0x10, 0x80, 0x0A, 0x20, 0x02, 0x21, 0x48, 0x3A, 0x10, 0x70, 0x51, 0x70,
    0x14, 0x32, 0x02, 0x27, 0x10, 0x70, 0x57, 0x70, 0x14, 0x32, 0x10, 0x70, 0x51, 0x70, 0x14, 0x32, 0x10, 0x70, 0x51, 0x70, 0x04, 0x27, 0x26, 0x1C, 0x18, 0x68,
    0x7A, 0x49, 0x08, 0x40, 0x80, 0x21, 0x89, 0x01, 0x08, 0x43, 0x18, 0x60, 0x78, 0x48, 0x32, 0x18, 0x11, 0x78, 0x1F, 0x20, 0x40, 0x42, 0x08, 0x40, 0x10, 0x70,
    0x75, 0x49, 0x75, 0x18, 0x28, 0x68, 0x00, 0x28, 0x08, 0xD1, 0x74, 0x48, 0x74, 0x49, 0x40, 0x1A, 0x74, 0x4A, 0x00, 0x21, 0x00, 0x23, 0x01, 0xF0, 0xED, 0xF8,
    0x28, 0x60, 0x28, 0x68, 0x81, 0xF1, 0x5B, 0xFC, 0x71, 0x4A, 0xB5, 0x18, 0x28, 0x68, 0x00, 0x28, 0x08, 0xD1, 0x6F, 0x48, 0x70, 0x49, 0x40, 0x1A, 0x70, 0x4A,
    0x00, 0x21, 0x00, 0x23, 0x01, 0xF0, 0xDC, 0xF8, 0x28, 0x60, 0x28, 0x68, 0x81, 0xF1, 0x10, 0xFC, 0x8D, 0x23, 0x1B, 0x01, 0xF5, 0x18, 0x28, 0x68, 0x00, 0x28,
    0x06, 0xD1, 0x69, 0x48, 0x6A, 0x4A, 0x01, 0x21, 0x00, 0x23, 0x01, 0xF0, 0xCC, 0xF8, 0x28, 0x60, 0x28, 0x68, 0x67, 0x49, 0x82, 0xF1, 0x89, 0xFA, 0x0B, 0xF1,
    0xC5, 0xFB, 0x00, 0x06, 0x00, 0x0E, 0x48, 0x4D, 0x63, 0x19, 0x01, 0x21, 0x08, 0x40, 0x80, 0x00, 0x1A, 0x78, 0x05, 0x21, 0x49, 0x42, 0x11, 0x40, 0x01, 0x43,
    0x19, 0x70,
];

const OWNER_ROM_STARTUP_FOLLOW_ON_LITERAL_POOL_BYTES: [u8; OWNER_ROM_STARTUP_FOLLOW_ON_LITERAL_POOL_BYTE_COUNT] = [
    0xFF, 0x1F, 0xFE, 0xFF, 0x89, 0x08, 0x00, 0x00, 0xC8, 0x08, 0x00, 0x00, 0x04, 0x85, 0x19, 0x08, 0x20, 0x82, 0x19, 0x08, 0x98, 0xD7, 0x1D, 0x08, 0xCC, 0x08,
    0x00, 0x00, 0x20, 0x82, 0x19, 0x08, 0xD8, 0x80, 0x19, 0x08, 0xA0, 0xD7, 0x1D, 0x08, 0xC8, 0x09, 0x00, 0x00, 0xA8, 0xD7, 0x1D, 0x08, 0x63, 0x59, 0x89, 0x49,
];

const OWNER_ROM_STARTUP_HARDWARE_SETUP_BYTE_COUNT: usize =
    (OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS - OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS) as usize;
const OWNER_ROM_STARTUP_HARDWARE_SETUP_LITERAL_POOL_START_ADDRESS: u32 = 0x0801_7DC4;
const OWNER_ROM_STARTUP_HARDWARE_SETUP_LITERAL_POOL_BYTE_COUNT: usize = 0x0020;

const OWNER_ROM_STARTUP_HARDWARE_SETUP_BYTES: [u8; OWNER_ROM_STARTUP_HARDWARE_SETUP_BYTE_COUNT] = [
    0x39, 0x4C, 0xA2, 0x79, 0x7F, 0x25, 0x28, 0x1C, 0x10, 0x40, 0xA0, 0x71, 0x39, 0x40, 0x00, 0x29, 0x0C, 0xD0, 0xE1, 0x79, 0x03, 0x20, 0x08, 0x40, 0x02, 0x28,
    0x07, 0xD1, 0x3F, 0xF0, 0x82, 0xFC, 0xC0, 0x01, 0xA2, 0x79, 0x29, 0x1C, 0x11, 0x40, 0x01, 0x43, 0xA1, 0x71, 0x01, 0xF0, 0xD8, 0xF8, 0x01, 0xF0, 0xB4, 0xFD,
    0x01, 0xF0, 0x62, 0xFE, 0x35, 0x4B, 0x00, 0x20, 0x18, 0x80, 0x50, 0x4A, 0x10, 0x88, 0x08, 0x21, 0x08, 0x43, 0x10, 0x80, 0x32, 0x4A, 0x10, 0x88, 0x01, 0x21,
    0x08, 0x43, 0x10, 0x80, 0x02, 0x32, 0x10, 0x88, 0x08, 0x43, 0x10, 0x80, 0x19, 0x80, 0x49, 0x49, 0x4A, 0x4A, 0x10, 0x1C, 0x08, 0x80, 0x27, 0x4C, 0x49, 0x4B,
    0xE1, 0x18, 0x01, 0x20, 0x40, 0x42, 0x08, 0x60, 0x47, 0x48, 0x20, 0x80, 0x01, 0x20, 0x40, 0x42, 0x60, 0x80, 0x00, 0xF0, 0x57, 0xFA, 0x00, 0xF0, 0x71, 0xFD,
    0x00, 0xF0, 0xB5, 0xF8, 0x21, 0x4D, 0x64, 0x19, 0x20, 0x78, 0x08, 0x21, 0x08, 0x43, 0x20, 0x70,
];

const OWNER_ROM_STARTUP_HARDWARE_SETUP_LITERAL_POOL_BYTES: [u8; OWNER_ROM_STARTUP_HARDWARE_SETUP_LITERAL_POOL_BYTE_COUNT] = [
    0x04, 0x00, 0x00, 0x02, 0x80, 0x00, 0x00, 0x02, 0xFF, 0x7F, 0x00, 0x00, 0x84, 0x08, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x30, 0x01, 0x00, 0x04, 0xB0, 0xD7,
    0x1D, 0x08, 0xB8, 0xD7, 0x1D, 0x08,
];

const OWNER_ROM_STARTUP_MODE_BRANCH_BYTE_COUNT: usize =
    (OWNER_ROM_STARTUP_MODE_BRANCH_BLOCK_END_ADDRESS - OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS) as usize;

const OWNER_ROM_STARTUP_MODE_BRANCH_BYTES: [u8; OWNER_ROM_STARTUP_MODE_BRANCH_BYTE_COUNT] = [
    0x15, 0x4C, 0xE1, 0x79, 0x03, 0x20, 0x08, 0x40, 0x02, 0x28, 0x00, 0xD0, 0x8F, 0xE0, 0x3C, 0x48, 0x00, 0x88, 0xC0, 0x43, 0x00, 0x04, 0x00, 0x0C, 0x00, 0x21,
    0x00, 0xF0, 0x16, 0xFE, 0xE1, 0x79, 0x04, 0x20, 0x40, 0x42, 0x08, 0x40, 0xE0, 0x71, 0xA1, 0x79, 0x80, 0x20, 0x08, 0x40, 0x00, 0x28, 0x6D, 0xD1, 0x7F, 0x20,
    0x08, 0x40, 0xA0, 0x71, 0x33, 0x4A, 0x40, 0x20, 0x00, 0x21, 0x00, 0x23, 0x01, 0xF0, 0x69, 0xF8, 0x31, 0x4A, 0x08, 0x21, 0x3B, 0xF0, 0xC9, 0xFF, 0x7B, 0xE0,
    0x04, 0x02, 0x00, 0x04, 0x14, 0x40, 0x00, 0x00, 0xF8, 0xFF, 0x03, 0x02, 0x80, 0x00, 0x00, 0x04, 0x82, 0x00, 0x00, 0x04, 0xFF, 0xCC, 0x00, 0x00, 0xF4, 0x00,
    0x00, 0x08, 0x00, 0xFE, 0xFF, 0xFC, 0xFE, 0xFF, 0x00, 0x05, 0x4C, 0x03, 0x00, 0x03, 0x88, 0x08, 0x00, 0x00, 0x8A, 0x08, 0x00, 0x00, 0x08, 0x02, 0x00, 0x04,
    0x00, 0x02, 0x00, 0x04, 0x75, 0x8B, 0x01, 0x08, 0x14, 0x00, 0x00, 0x03, 0x0E, 0x00, 0x00, 0x05, 0x0C, 0x01, 0x00, 0x08, 0x4C, 0x00, 0x00, 0x03, 0x81, 0x80,
    0x01, 0x08, 0xC4, 0x08, 0x00, 0x00, 0xFC, 0x7F, 0x00, 0x03, 0x90, 0xD7, 0x1D, 0x08, 0x00, 0x02, 0x00, 0x05, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0xFF, 0x03, 0x00, 0x00, 0xFF, 0x1F, 0xFE, 0xFF, 0x89, 0x08, 0x00, 0x00, 0xC8, 0x08, 0x00, 0x00, 0x04, 0x85, 0x19, 0x08, 0x20, 0x82, 0x19, 0x08, 0x98, 0xD7,
    0x1D, 0x08, 0xCC, 0x08, 0x00, 0x00, 0x20, 0x82, 0x19, 0x08, 0xD8, 0x80, 0x19, 0x08, 0xA0, 0xD7, 0x1D, 0x08, 0xC8, 0x09, 0x00, 0x00, 0xA8, 0xD7, 0x1D, 0x08,
    0x63, 0x59, 0x89, 0x49, 0x04, 0x00, 0x00, 0x02, 0x80, 0x00, 0x00, 0x02, 0xFF, 0x7F, 0x00, 0x00, 0x84, 0x08, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x30, 0x01,
    0x00, 0x04, 0xB0, 0xD7, 0x1D, 0x08, 0xB8, 0xD7, 0x1D, 0x08, 0x06, 0x4C, 0xE4, 0x20, 0x00, 0x21, 0x22, 0x1C, 0x00, 0x23, 0x00, 0xF0, 0xFD, 0xFF, 0x08, 0x21,
    0x22, 0x1C, 0x02, 0x23, 0x3D, 0xF0, 0x02, 0xFE, 0x0E, 0xE0, 0x00, 0x00, 0xB8, 0xD7, 0x1D, 0x08, 0x09, 0x4C, 0x30, 0x20, 0x00, 0x21, 0x22, 0x1C, 0x00, 0x23,
    0x00, 0xF0, 0xED, 0xFF, 0x07, 0x4B, 0x01, 0x21, 0x22, 0x1C, 0x02, 0xF0, 0x9C, 0xFA, 0x01, 0xF0, 0x22, 0xFE, 0xC5, 0xF1, 0xA8, 0xFC, 0x00, 0xF0, 0x06, 0xF8,
    0xF8, 0xE7, 0x00, 0x00, 0xC0, 0xD7, 0x1D, 0x08, 0x35, 0xB0, 0x01, 0x08,
];
