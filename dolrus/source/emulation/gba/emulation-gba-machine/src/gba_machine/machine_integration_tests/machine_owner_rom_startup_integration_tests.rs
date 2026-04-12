use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::{GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::GbaMachine;
use super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword, write_word};

const OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS: u32 = 0x0801_7A00;
const OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS: u32 = 0x0801_8BC0;
const OWNER_ROM_ALLOCATOR_STUB_ADDRESS: u32 = 0x0801_8DB4;
const OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS: u32 = 0x081D_A69C;
const OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS: u32 = 0x081D_A6AC;
const OWNER_ROM_FREE_TAG_ADDRESS: u32 = 0x081D_D7C8;
const OWNER_ROM_RETURN_SENTINEL_ADDRESS: u32 = 0x081D_D7D0;
const OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS: u32 = 0x0801_7AEA;
const OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS: u32 = 0x0801_7B58;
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
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD: u32 = 0x0000_0200;
const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD: u32 = 0x0000_0000;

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

fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_header_complement_check(&rom_bytes);

    rom_bytes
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

fn write_allocator_return_stub_to_rom(rom_bytes: &mut [u8]) {
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_ALLOCATOR_STUB_ADDRESS, 0x4800);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_ALLOCATOR_STUB_ADDRESS + 2, 0x4770);
    write_word_bytes_to_rom(rom_bytes, OWNER_ROM_ALLOCATOR_STUB_ADDRESS + 4, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
}

fn copy_bytes_to_rom(
    rom_bytes: &mut [u8],
    address: u32,
    bytes: &[u8],
) {
    let offset = (address - 0x0800_0000) as usize;
    rom_bytes[offset..offset + bytes.len()].copy_from_slice(bytes);
}

fn write_halfword_bytes_to_rom(
    rom_bytes: &mut [u8],
    address: u32,
    value: u16,
) {
    let offset = (address - 0x0800_0000) as usize;
    rom_bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_word_bytes_to_rom(
    rom_bytes: &mut [u8],
    address: u32,
    value: u32,
) {
    let offset = (address - 0x0800_0000) as usize;
    rom_bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn read_word(
    machine: &GbaMachine,
    address: u32,
) -> u32 {
    let lower_halfword = u32::from(read_halfword(machine, address));
    let upper_halfword = u32::from(read_halfword(machine, address + 2));

    lower_halfword | (upper_halfword << 16)
}

fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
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
