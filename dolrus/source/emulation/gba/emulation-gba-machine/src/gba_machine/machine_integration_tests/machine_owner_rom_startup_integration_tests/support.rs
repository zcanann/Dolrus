use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET};

use super::super::super::GbaMachine;
pub(super) use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword, read_word, write_halfword, write_word};
use super::super::machine_test_support::{build_test_cartridge_rom, copy_bytes_to_rom, write_halfword_bytes_to_rom, write_word_bytes_to_rom};

#[path = "rom_bytes.rs"]
mod rom_bytes;

pub(super) use rom_bytes::{
    copy_owner_rom_blank_save_init_function_bytes, copy_owner_rom_mode_two_entry_bytes, copy_owner_rom_startup_follow_on_bytes,
    copy_owner_rom_startup_hardware_setup_bytes, copy_owner_rom_startup_loop_first_service_bytes, copy_owner_rom_startup_loop_flag_service_bytes,
    copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes, copy_owner_rom_startup_loop_front_bytes,
    copy_owner_rom_startup_loop_optional_service_bytes, copy_owner_rom_startup_loop_second_service_bytes, copy_owner_rom_startup_loop_tail_bytes,
    copy_owner_rom_startup_loop_tail_final_service_bytes, copy_owner_rom_startup_loop_tail_prepare_bytes, copy_owner_rom_startup_mode_branch_bytes,
    copy_owner_rom_startup_prologue_continuation_bytes, copy_owner_rom_startup_prologue_function_bytes,
};

pub(super) const OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS: u32 = 0x0801_7A00;
pub(super) const OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS: u32 = 0x0801_8BC0;
pub(super) const OWNER_ROM_ALLOCATOR_STUB_ADDRESS: u32 = 0x0801_8DB4;
pub(super) const OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS: u32 = 0x0801_8DEC;
pub(super) const OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS: u32 = 0x0300_7CD0;
pub(super) const OWNER_ROM_ALLOCATOR_POINTER_STRIDE: u32 = 0x0000_1000;
pub(super) const OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS: u32 = 0x081D_A69C;
pub(super) const OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS: u32 = 0x081D_A6AC;
pub(super) const OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS: u32 = 0x0819_9498;
pub(super) const OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS: u32 = 0x0819_9424;
pub(super) const OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS: u32 = 0x0819_A138;
pub(super) const OWNER_ROM_MODE_QUERY_STUB_ADDRESS: u32 = 0x0812_33B4;
pub(super) const OWNER_ROM_FIRST_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_8E24;
pub(super) const OWNER_ROM_SECOND_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_97E0;
pub(super) const OWNER_ROM_THIRD_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_9940;
pub(super) const OWNER_ROM_FOURTH_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_8170;
pub(super) const OWNER_ROM_FIFTH_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_87A8;
pub(super) const OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS: u32 = 0x0801_7E34;
pub(super) const OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS: u32 = 0x0801_9A64;
pub(super) const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS: u32 = 0x081D_D774;
pub(super) const OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS: u32 = 0x0801_AC7C;
pub(super) const OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS: u32 = 0x0801_8FC4;
pub(super) const OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS: u32 = 0x0819_B9B4;
pub(super) const OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS: u32 = 0x0819_BA10;
pub(super) const OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS: u32 = 0x0801_9628;
pub(super) const OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS: u32 = 0x0801_89C4;
pub(super) const OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS: u32 = 0x0801_8A68;
pub(super) const OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS: u32 = 0x081D_A6C0;
pub(super) const OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS: u32 = 0x081D_A6A0;
pub(super) const OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS: u32 = 0x081D_A6C8;
pub(super) const OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_SOUND_BIAS_ZERO_STUB_ADDRESS: u32 = 0x081D_A6B0;
pub(super) const OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS: u32 = 0x0801_9F24;
pub(super) const OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS: u32 = 0x0801_8818;
pub(super) const OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS: u32 = 0x0801_8920;
pub(super) const OWNER_ROM_MODE_TWO_CLEAR_STATUS_INIT_STUB_ADDRESS: u32 = 0x0805_3CB4;
pub(super) const OWNER_ROM_MODE_TWO_SET_STATUS_INIT_STUB_ADDRESS: u32 = 0x0805_5A00;
pub(super) const OWNER_ROM_NON_MODE_TWO_STARTUP_INIT_STUB_ADDRESS: u32 = 0x0801_A354;
pub(super) const OWNER_ROM_FREE_TAG_ADDRESS: u32 = 0x081D_D7C8;
pub(super) const OWNER_ROM_RETURN_SENTINEL_ADDRESS: u32 = 0x081D_D7D0;
pub(super) const OWNER_ROM_MODE_TWO_REPEAT_GROUP_TABLE_END_ADDRESS: u32 = 0x0839_EC7C;
pub(super) const OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS: u32 = 0x0801_7AEA;
pub(super) const OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS: u32 = 0x0801_7B58;
pub(super) const OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS: u32 = 0x0801_7C44;
pub(super) const OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS: u32 = 0x0801_7CD6;
pub(super) const OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS: u32 = 0x0801_7E1C;
pub(super) const OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS: u32 = 0x0801_7F1C;
pub(super) const OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS: u32 = 0x0801_8AB2;
pub(super) const OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS: u32 = 0x0801_7F2A;
pub(super) const OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS: u32 = 0x0801_7F8A;
pub(super) const OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS: u32 = 0x0801_8060;
pub(super) const OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_MODE_TWO_RETURN_ADDRESS: u32 = 0x0801_8906;
pub(super) const OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS: u32 = 0x0801_7E28;
pub(super) const OWNER_ROM_STACK_POINTER: u32 = 0x0300_7CE0;
pub(super) const OWNER_ROM_STARTUP_STACK_POINTER: u32 = 0x0300_7FFC;
pub(super) const OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS: u32 = 0x0800_00F4;
pub(super) const OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS: u32 = 0x0300_7A00;
pub(super) const OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS: u32 = 0x0300_1BD8;
pub(super) const OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT: u32 = 0x0000_170A;
pub(super) const OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS: u32 = 0x0200_0C80;
pub(super) const OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT: u32 = 0x0000_FCDE;
pub(super) const OWNER_ROM_FREE_METADATA_ADDRESS: u32 = 0x0300_1BE4;
pub(super) const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER: u32 = 0x0200_0C90;
pub(super) const OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT: u32 = 0x0000_0800;
pub(super) const OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER: u32 = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
pub(super) const OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER: u32 = OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
pub(super) const OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER: u32 = OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
pub(super) const OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER: u32 = OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
pub(super) const OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER: u32 =
    OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE;
pub(super) const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD: u32 = 0x0000_0200;
pub(super) const OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD: u32 = 0x0000_0000;
pub(super) const OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS: u32 = 0x0300_034C;
pub(super) const OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0078;
pub(super) const OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_TRANSFORM_FLAGS_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0079;
pub(super) const OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_BASE_MASK_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_007A;
pub(super) const OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_007C;
pub(super) const OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0080;
pub(super) const OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_001C;
pub(super) const OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0024;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0028;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 2;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 4;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 6;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 8;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 9;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 0x0A;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 0x0B;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 0x0C;
pub(super) const OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_MODE_TWO_INPUT_STATE_ADDRESS + 0x0D;
pub(super) const OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0030;
pub(super) const OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0044;
pub(super) const OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0058;
pub(super) const OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_006C;
pub(super) const OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS + 0x0000_000C;
pub(super) const OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0880;
pub(super) const OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0884;
pub(super) const OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0888;
pub(super) const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_088A;
pub(super) const OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_TRIGGER_MASK_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_088B;
pub(super) const OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08C1;
pub(super) const OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08C8;
pub(super) const OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08CC;
pub(super) const OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08D0;
pub(super) const OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_09CC;
pub(super) const OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_09DC;
pub(super) const OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_RELOAD_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS + 2;
pub(super) const OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS + 4;
pub(super) const OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_CONTEXT_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_09C0;
pub(super) const OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_OUTPUT_POINTER_SLOT_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_09C4;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_088D;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_ACCUMULATOR_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0890;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_LIMIT_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0892;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TICK_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0893;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TARGET_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0894;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_DELTA_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0896;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_ACCUMULATOR_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_089C;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_SHADOW_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08A0;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_LIMIT_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08A8;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TICK_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08AA;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TARGET_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08AC;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_DELTA_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08B0;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_ACCUMULATOR_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_089E;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_SHADOW_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08A2;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_LIMIT_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08A9;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TICK_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08AB;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TARGET_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08AE;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_DELTA_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08B2;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_ACCUMULATOR_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08A4;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_LIMIT_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08B4;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TICK_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08B6;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TARGET_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08B8;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_DELTA_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08BC;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_ACCUMULATOR_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08A6;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_LIMIT_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08B5;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TICK_BYTE_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08B7;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TARGET_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08BA;
pub(super) const OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_DELTA_HALFWORD_ADDRESS: u32 = OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_08BE;
pub(super) const OWNER_ROM_STARTUP_FLAG_BASE_ADDRESS: u32 = 0x0203_FFF8;
pub(super) const OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS: u32 = OWNER_ROM_STARTUP_FLAG_BASE_ADDRESS + 6;
pub(super) const OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS: u32 = OWNER_ROM_STARTUP_FLAG_BASE_ADDRESS + 7;
pub(super) const OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS: u32 = 0x0200_0004;
pub(super) const OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS: u32 = 0x0200_0080;
pub(super) const OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS: u32 = 0x0200_0000;
pub(super) const OWNER_ROM_IO_BASE_ADDRESS: u32 = 0x0400_0000;
pub(super) const OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS: u32 = 0x0400_0132;
pub(super) const OWNER_ROM_IO_IE_HALFWORD_ADDRESS: u32 = 0x0400_0200;
pub(super) const OWNER_ROM_IO_IME_HALFWORD_ADDRESS: u32 = 0x0400_0208;
pub(super) const OWNER_ROM_IO_DMA0_CONTROL_HALFWORD_ADDRESS: u32 = 0x0400_00BA;
pub(super) const OWNER_ROM_IO_DMA1_CONTROL_HALFWORD_ADDRESS: u32 = 0x0400_00C6;
pub(super) const OWNER_ROM_IO_DMA2_CONTROL_HALFWORD_ADDRESS: u32 = 0x0400_00D2;
pub(super) const OWNER_ROM_IO_DMA3_CONTROL_HALFWORD_ADDRESS: u32 = 0x0400_00DE;
pub(super) const OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS: u32 = 0x081D_D7C0;
pub(super) const OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS: u32 = 0x0801_B035;

pub(super) fn build_owner_rom_test_cartridge() -> Vec<u8> {
    let rom_byte_count = ((OWNER_ROM_RETURN_SENTINEL_ADDRESS + 4).max(OWNER_ROM_MODE_TWO_REPEAT_GROUP_TABLE_END_ADDRESS) - 0x0800_0000) as usize;
    build_test_cartridge_rom(rom_byte_count)
}

pub(super) fn write_owner_rom_common_blank_save_scaffolding(rom_bytes: &mut [u8]) {
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
}

pub(super) fn write_owner_rom_common_startup_scaffolding(rom_bytes: &mut [u8]) {
    write_owner_rom_common_blank_save_scaffolding(rom_bytes);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 0xDF01);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2, 0x4770);
}

pub(super) fn write_owner_rom_follow_on_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS);
}

pub(super) fn write_owner_rom_hardware_setup_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FIRST_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SECOND_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_THIRD_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FOURTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FIFTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
}

pub(super) fn write_owner_rom_mode_branch_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_CLEAR_STATUS_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_SET_STATUS_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_NON_MODE_TWO_STARTUP_INIT_STUB_ADDRESS);
}

pub(super) fn write_owner_rom_startup_loop_front_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
}

pub(super) fn write_owner_rom_startup_loop_tail_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS);
}

pub(super) fn initialize_owner_rom_blank_save_entry(machine: &mut GbaMachine) {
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
}

pub(super) fn initialize_owner_rom_startup_entry(machine: &mut GbaMachine) {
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
}

pub(super) fn initialize_owner_rom_follow_on_startup_state(machine: &mut GbaMachine) {
    initialize_allocator_stub_state(machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, 0xDEAD_BEEF);
    write_word(machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_halfword(machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, 0x0000);
    fill_owner_rom_runtime_descriptors(machine, 0xFF);
    seed_owner_rom_post_blank_save_allocation(machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    initialize_owner_rom_startup_entry(machine);
}

pub(super) fn initialize_owner_rom_hardware_setup_startup_state(machine: &mut GbaMachine) {
    initialize_owner_rom_follow_on_startup_state(machine);
    write_word(machine, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0)
        .unwrap();
    write_halfword(machine, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS, 0);
    write_halfword(machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET), 0);
    write_halfword(machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET), 0);
    write_halfword(machine, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, 0xFF)
        .unwrap();
}

pub(super) fn initialize_owner_rom_shared_startup_loop_entry_state(machine: &mut GbaMachine) {
    initialize_owner_rom_hardware_setup_startup_state(machine);
    write_word(
        machine,
        OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS,
        OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER,
    );
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, 0x7F)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER)?;
            register_file.write_register(1, 0x0000_0001)?;
            register_file.write_register(2, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS)?;
            register_file.write_register(3, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS + 4)
        })
        .unwrap();
}

pub(super) fn write_allocator_return_stub_to_rom(rom_bytes: &mut [u8]) {
    write_allocator_return_stub_to_rom_address(rom_bytes, OWNER_ROM_ALLOCATOR_STUB_ADDRESS);
}

pub(super) fn write_allocator_return_stub_to_rom_address(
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

pub(super) fn write_owner_rom_return_stub_to_rom(
    rom_bytes: &mut [u8],
    address: u32,
) {
    write_halfword_bytes_to_rom(rom_bytes, address, 0x4770);
}

pub(super) fn write_owner_rom_mode_query_stub_to_rom(rom_bytes: &mut [u8]) {
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_MODE_QUERY_STUB_ADDRESS, 0x2001);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_MODE_QUERY_STUB_ADDRESS + 2, 0x4770);
}

pub(super) fn initialize_allocator_stub_state(
    machine: &mut GbaMachine,
    next_pointer: u32,
) {
    write_word(machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, next_pointer);
}

pub(super) fn step_machine_until_current_instruction_address(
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

fn fill_owner_rom_runtime_descriptors(
    machine: &mut GbaMachine,
    value: u8,
) {
    for descriptor_address in [
        OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS,
    ] {
        machine.memory_map.write_u8(descriptor_address, value).unwrap();
        machine
            .memory_map
            .write_u8(descriptor_address + 1, value)
            .unwrap();
    }
}

fn seed_owner_rom_post_blank_save_allocation(machine: &mut GbaMachine) {
    write_word(machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(
        machine,
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT - 4,
        0x5566_7788,
    );
}
