use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{
    ARM_GENERAL_REGISTER_COUNT, ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode,
};
use emulation_gba_cartridge::GbaCartridgeSaveType;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_io::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3CNT_LO_OFFSET,
    GBA_IO_REGISTER_DMA3DAD_HI_OFFSET, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET, GBA_IO_REGISTER_IE_OFFSET,
    GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET,
    GBA_IO_REGISTER_WAITCNT_OFFSET,
};
use emulation_gba_memory::{GbaMemoryMapDirectSafeLoadSurface, GbaMemoryMapDirectSafeStoreSurface};

use super::super::{
    GbaMachine, arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind, arm7tdmi_execution_diagnostics::GbaMachineArm7tdmiMachineWorkRamWriteContext,
    arm7tdmi_timing::GbaMachineArm7tdmiAccessRegion,
};
use super::execution_test_support::{build_test_cartridge_rom, write_halfword, write_word};
use crate::{
    GbaMachineArm7tdmiBlockFallbackReason, GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason, GbaMachineArm7tdmiDirectSafeSpanRunStopReason,
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineStepOutcome,
};

const FIRST_INSTRUCTION_ADDRESS: u32 = 0x0200_0000;
const SECOND_INSTRUCTION_ADDRESS: u32 = FIRST_INSTRUCTION_ADDRESS + 4;
const THIRD_INSTRUCTION_ADDRESS: u32 = FIRST_INSTRUCTION_ADDRESS + 8;
const BRANCH_INSTRUCTION_ADDRESS: u32 = FIRST_INSTRUCTION_ADDRESS + 12;
const THUMB_FIRST_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
const THUMB_SECOND_INSTRUCTION_ADDRESS: u32 = THUMB_FIRST_INSTRUCTION_ADDRESS + 2;
const THUMB_THIRD_INSTRUCTION_ADDRESS: u32 = THUMB_FIRST_INSTRUCTION_ADDRESS + 4;
const THUMB_BRANCH_INSTRUCTION_ADDRESS: u32 = THUMB_FIRST_INSTRUCTION_ADDRESS + 6;
const ARM_DATA_ADDRESS: u32 = 0x0200_2000;
const ARM_HALFWORD_DATA_ADDRESS: u32 = 0x0200_2800;
const ARM_PALETTE_DATA_ADDRESS: u32 = 0x0500_0020;
const ARM_OAM_DATA_ADDRESS: u32 = 0x0700_0020;
const ARM_PC_LITERAL_DATA_ADDRESS: u32 = FIRST_INSTRUCTION_ADDRESS + 16;
const ARM_PC_LITERAL_DATA_VALUE: u32 = 0x2468_ACE0;
const THUMB_DATA_ADDRESS: u32 = 0x0200_2404;
const THUMB_VRAM_DATA_ADDRESS: u32 = 0x0600_4000;
const ARM_ADD_R0_OPCODE: u32 = 0xE280_0001;
const ARM_ADD_R1_OPCODE: u32 = 0xE281_1001;
const ARM_ADD_R2_OPCODE: u32 = 0xE282_2001;
const ARM_ADD_R2_REPLACEMENT_OPCODE: u32 = 0xE282_2002;
const ARM_EQ_BRANCH_OPCODE: u32 = 0x0A00_0000;
const ARM_BRANCH_TO_SECOND_INSTRUCTION_OPCODE: u32 = 0xEAFF_FFFF;
const ARM_BRANCH_TO_BLOCK_START_OPCODE: u32 = 0xEAFF_FFFB;
const ARM_EQ_LDR_R1_FROM_R0_OPCODE: u32 = 0x0590_1000;
const ARM_EQ_LDR_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE: u32 = 0x0790_1003;
const ARM_LDR_R1_FROM_R0_OPCODE: u32 = 0xE590_1000;
const ARM_LDR_R1_FROM_PC_PLUS_4_OPCODE: u32 = 0xE59F_1004;
const ARM_LDR_R1_FROM_R0_POST_INCREMENT_4_OPCODE: u32 = 0xE4B0_1004;
const ARM_LDR_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE: u32 = 0xE790_1003;
const ARM_LDR_R1_FROM_R0_R3_POST_INCREMENT_OPCODE: u32 = 0xE690_1003;
const ARM_LDRB_R1_FROM_R0_OPCODE: u32 = 0xE5D0_1000;
const ARM_LDRB_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE: u32 = 0xE7D0_1003;
const ARM_LDRH_R1_FROM_R0_POST_INCREMENT_2_OPCODE: u32 = 0xE0D0_10B2;
const ARM_LDRSH_R1_FROM_R0_OPCODE: u32 = 0xE1D0_10F0;
const ARM_STR_R1_TO_R0_OPCODE: u32 = 0xE580_1000;
const ARM_STR_R1_TO_R0_IMMEDIATE_1024_OPCODE: u32 = 0xE580_1400;
const ARM_STR_R1_TO_R0_POST_INCREMENT_4_OPCODE: u32 = 0xE4A0_1004;
const ARM_STR_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE: u32 = 0xE780_1003;
const ARM_STR_R1_TO_R0_R3_POST_INCREMENT_OPCODE: u32 = 0xE680_1003;
const ARM_STRH_R1_TO_R0_OPCODE: u32 = 0xE1C0_10B0;
const ARM_STRH_R1_TO_R0_POST_INCREMENT_2_OPCODE: u32 = 0xE0C0_10B2;
const ARM_STRH_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE: u32 = 0xE180_10B3;
const ARM_LDMIA_R0_WRITEBACK_R1_R3_OPCODE: u32 = 0xE8B0_000A;
const ARM_STMIA_R0_WRITEBACK_R1_R3_OPCODE: u32 = 0xE8A0_000A;
const ARM_MUL_R1_R2_R3_OPCODE: u32 = 0xE001_0392;
const ARM_MRS_R1_CPSR_OPCODE: u32 = 0xE10F_1000;
const ARM_MSR_CPSR_FLAGS_IMMEDIATE_OPCODE: u32 = 0xE328_F480;
const THUMB_HIGH_REGISTER_NOP_OPCODE: u16 = 0x46C0;
const THUMB_MOV_PC_R8_OPCODE: u16 = 0x46C7;
const THUMB_MOV_R0_ONE_OPCODE: u16 = 0x2001;
const THUMB_MOV_R2_TWO_OPCODE: u16 = 0x2202;
const THUMB_ADD_R0_TWO_OPCODE: u16 = 0x3002;
const THUMB_CMP_R0_THREE_OPCODE: u16 = 0x2803;
const THUMB_LDR_R1_R2_IMMEDIATE_OPCODE: u16 = 0x6851;
const THUMB_LDRB_R1_R2_IMMEDIATE_OPCODE: u16 = 0x79D1;
const THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE: u16 = 0x89D1;
const THUMB_LDR_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x58D1;
const THUMB_LDRB_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x5CD1;
const THUMB_LDRH_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x5AD1;
const THUMB_LDRSB_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x56D1;
const THUMB_LDRSH_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x5ED1;
const THUMB_STR_R1_R2_IMMEDIATE_0_OPCODE: u16 = 0x6011;
const THUMB_STR_R1_R2_IMMEDIATE_OPCODE: u16 = 0x6051;
const THUMB_STR_R1_R2_IMMEDIATE_8_OPCODE: u16 = 0x6091;
const THUMB_STRB_R1_R2_IMMEDIATE_OPCODE: u16 = 0x71D1;
const THUMB_STRH_R1_R2_IMMEDIATE_OPCODE: u16 = 0x81D1;
const THUMB_STR_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x50D1;
const THUMB_STRB_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x54D1;
const THUMB_STRH_R1_R2_R3_REGISTER_OFFSET_OPCODE: u16 = 0x52D1;
const THUMB_LDR_R1_LITERAL_EWRAM_OPCODE: u16 = 0x493F;
const THUMB_LDR_R1_LITERAL_MAX_OFFSET_OPCODE: u16 = 0x49FF;
const THUMB_POP_R0_R1_OPCODE: u16 = 0xBC03;
const THUMB_PUSH_R0_R1_OPCODE: u16 = 0xB403;
const THUMB_PUSH_R0_R1_LR_OPCODE: u16 = 0xB503;
const THUMB_LDMIA_R2_R0_R1_OPCODE: u16 = 0xCA03;
const THUMB_LDMIA_R0_R0_R1_OPCODE: u16 = 0xC803;
const THUMB_STMIA_R2_R0_R1_OPCODE: u16 = 0xC203;
const THUMB_STMIA_R2_R0_R1_R3_OPCODE: u16 = 0xC20B;
const THUMB_BRANCH_TO_THIRD_INSTRUCTION_OPCODE: u16 = 0xE000;
const THUMB_BRANCH_TO_BLOCK_START_OPCODE: u16 = 0xE7FB;
const THUMB_LITERAL_EWRAM_DATA_ADDRESS: u32 = 0x0200_0200;
const THUMB_STACK_DATA_ADDRESS: u32 = 0x0200_3000;
const THUMB_STACK_FIRST_VALUE: u32 = 0xCAFE_BABE;
const THUMB_STACK_SECOND_VALUE: u32 = 0x1357_9BDF;
const THUMB_STACK_LINK_VALUE: u32 = 0x0800_2469;
const THUMB_IWRAM_IO_PROOF_FIRST_INSTRUCTION_ADDRESS: u32 = 0x03FF_FC00;
const THUMB_IWRAM_IO_PROOF_SECOND_INSTRUCTION_ADDRESS: u32 = THUMB_IWRAM_IO_PROOF_FIRST_INSTRUCTION_ADDRESS + 2;
const THUMB_ROM_FIRST_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const THUMB_ROM_LITERAL_DATA_ADDRESS: u32 = 0x0800_0400;
const THUMB_ROM_BYTE_DATA_ADDRESS: u32 = THUMB_ROM_LITERAL_DATA_ADDRESS + 3;
const THUMB_ROM_BYTE_DATA_VALUE: u8 = 0xA5;
const THUMB_EEPROM_STATUS_ADDRESS: u32 = 0x0D00_0000;
const THUMB_SAVE_DATA_ADDRESS: u32 = 0x0E00_1234;
const THUMB_SAVE_DATA_VALUE: u8 = 0x5A;
const DISPSTAT_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_DISPSTAT_OFFSET as u32;
const DISPSTAT_TEST_VALUE: u16 = 0x0036;
const PPU_BLOCK_FIRST_WORD_VALUE: u32 = 0x0010_0038;
const PPU_BLOCK_SECOND_WORD_VALUE: u32 = 0x0201_0402;
const DMA3SAD_LO_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_DMA3SAD_LO_OFFSET as u32;
const DMA3DAD_LO_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_DMA3DAD_LO_OFFSET as u32;
const DMA3DAD_LO_TEST_VALUE: u16 = 0xBEEF;
const DMA3DAD_HI_TEST_VALUE: u16 = 0xCAFE;
const DMA3CNT_LO_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_DMA3CNT_LO_OFFSET as u32;
const DMA3CNT_HI_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_DMA3CNT_HI_OFFSET as u32;
const DMA_IMMEDIATE_WORD_STORE_VALUE: u32 = 0x8400_0001;
const DMA_HBLANK_WORD_STORE_VALUE: u32 = 0xA000_0001;
const DMA_HBLANK_CONTROL_VALUE: u16 = 0xA000;
const DMA_SOURCE_DATA_ADDRESS: u32 = 0x0200_3400;
const DMA_DESTINATION_DATA_ADDRESS: u32 = 0x0200_3410;
const DMA_SOURCE_DATA_VALUE: u32 = 0xDEAD_57A7;
const VCOUNT_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_VCOUNT_OFFSET as u32;
const VCOUNT_TEST_VALUE: u16 = 0x00A5;
const WAITCNT_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
const WAITCNT_TEST_VALUE: u16 = 0x4014;
const IE_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_IE_OFFSET as u32;
const IE_TEST_VALUE: u16 = 0x1234;
const IME_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_IME_OFFSET as u32;
const IME_TEST_VALUE: u16 = 0x0001;
const KEYINPUT_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_KEYINPUT_OFFSET as u32;
const KEYINPUT_TEST_VALUE: u16 = 0x02F7;
const SOUNDCNT_X_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_SOUNDCNT_X_OFFSET as u32;
const SOUNDCNT_LO_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET as u32;
const SOUNDCNT_HI_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET as u32;
const SOUND1CNT_HI_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET as u32;
const SOUND1CNT_X_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_SOUND1CNT_X_OFFSET as u32;
const SOUND1_RESTART_CONTROL_VALUE: u16 = 0x87FF;

#[test]
fn arm_work_ram_conservative_block_reuses_the_same_cached_block_after_looping_back() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_ADD_R0_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R1_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), ARM_ADD_R2_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), ARM_BRANCH_TO_BLOCK_START_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), ARM_ADD_R0_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn register_only_block_prefix_metadata_reports_no_runtime_fence() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let prefix_metadata = machine
        .active_arm7tdmi_block_prefix_metadata()
        .expect("expected an active block after first instruction");
    assert_eq!(prefix_metadata.first_runtime_fence_op_offset(), None);
    assert_eq!(prefix_metadata.first_memory_touch_op_offset(), None);
    assert_eq!(prefix_metadata.first_program_counter_write_op_offset(), None);
    assert_eq!(prefix_metadata.first_execution_mode_change_op_offset(), None);
    assert_eq!(prefix_metadata.first_register_only_run_break_op_offset(), None);
    assert_eq!(prefix_metadata.first_slow_path_op_offset(), None);
}

#[test]
fn load_block_prefix_metadata_reports_first_memory_runtime_fence() {
    let mut machine = build_arm_word_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let prefix_metadata = machine
        .active_arm7tdmi_block_prefix_metadata()
        .expect("expected an active block after first instruction");
    assert_eq!(prefix_metadata.first_runtime_fence_op_offset(), Some(0));
    assert_eq!(prefix_metadata.first_memory_touch_op_offset(), Some(0));
    assert_eq!(prefix_metadata.first_program_counter_write_op_offset(), None);
    assert_eq!(prefix_metadata.first_execution_mode_change_op_offset(), None);
    assert_eq!(prefix_metadata.first_register_only_run_break_op_offset(), Some(0));
    assert_eq!(prefix_metadata.first_slow_path_op_offset(), None);
}

#[test]
fn runtime_safe_tail_count_runs_register_only_tail_until_the_next_fence() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(machine.runtime_safe_active_arm7tdmi_block_tail_op_count_for_test(), 2);
}

#[test]
fn active_tail_cursor_view_bundles_next_op_address_mode_and_runtime_safe_count() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let active_tail_cursor = machine
        .active_arm7tdmi_block_tail_cursor_for_current_execution()
        .unwrap()
        .expect("expected an active tail cursor after first instruction");

    assert_eq!(active_tail_cursor.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(active_tail_cursor.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(active_tail_cursor.instruction_access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(active_tail_cursor.instruction_access_region(), GbaMachineArm7tdmiAccessRegion::Ewram);
    assert_eq!(active_tail_cursor.memory_plan_kind(), GbaMachineArm7tdmiBlockMemoryPlanKind::None);
    assert_eq!(active_tail_cursor.decoded_instruction().raw_opcode_bits, ARM_ADD_R1_OPCODE);
    assert_eq!(active_tail_cursor.remaining_runtime_safe_op_count(), 2);
    assert_eq!(active_tail_cursor.remaining_register_only_run_op_count(), 2);
}

#[test]
fn trusted_common_visible_rom_tail_consume_uses_carried_block_end() {
    let mut machine = build_thumb_rom_register_then_literal_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_ROM_FIRST_INSTRUCTION_ADDRESS);
    assert!(machine.arm7tdmi_has_active_block_cursor());
    let final_tail_cursor = machine
        .active_arm7tdmi_block_tail_cursor_for_current_execution()
        .unwrap()
        .expect("expected the literal load tail cursor after the first ROM instruction");
    let mut final_tail_cursor = final_tail_cursor;
    while !final_tail_cursor.has_trusted_block_end_after_one_op() {
        final_tail_cursor = machine
            .advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(final_tail_cursor, 1)
            .cursor()
            .expect("expected to walk to the final carried ROM tail cursor");
    }
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, final_tail_cursor.instruction_address() + 4)
        })
        .unwrap();

    assert!(final_tail_cursor.instruction_address_is_common_visible_rom());
    assert!(!final_tail_cursor.has_trusted_next_tail_cursor_after_one_op());
    assert!(final_tail_cursor.has_trusted_block_end_after_one_op());

    let consumed_tail_cursor = machine
        .consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(final_tail_cursor)
        .unwrap()
        .expect("expected trusted ROM tail cursor consume to succeed");

    assert_eq!(consumed_tail_cursor.instruction_address(), final_tail_cursor.instruction_address());
    assert!(consumed_tail_cursor.next_tail_cursor().is_none());
    assert!(!machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn trusted_common_visible_rom_tail_advance_uses_carried_block_end() {
    let mut machine = build_thumb_rom_register_then_literal_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_ROM_FIRST_INSTRUCTION_ADDRESS);
    let final_tail_cursor = machine
        .active_arm7tdmi_block_tail_cursor_for_current_execution()
        .unwrap()
        .expect("expected the literal load tail cursor after the first ROM instruction");
    let mut final_tail_cursor = final_tail_cursor;
    while !final_tail_cursor.has_trusted_block_end_after_one_op() {
        final_tail_cursor = machine
            .advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(final_tail_cursor, 1)
            .cursor()
            .expect("expected to walk to the final carried ROM tail cursor");
    }

    assert!(
        machine
            .advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(final_tail_cursor, 1)
            .is_block_end()
    );
    assert!(!machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn trusted_common_visible_rom_tail_two_op_advance_uses_carried_block_end() {
    let mut machine = build_thumb_rom_register_then_literal_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_ROM_FIRST_INSTRUCTION_ADDRESS);
    let tail_cursor = machine
        .active_arm7tdmi_block_tail_cursor_for_current_execution()
        .unwrap()
        .expect("expected the literal load tail cursor after the first ROM instruction");
    let mut tail_cursor = tail_cursor;
    while !tail_cursor.has_trusted_block_end_after_two_ops() {
        tail_cursor = machine
            .advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(tail_cursor, 1)
            .cursor()
            .expect("expected to walk to the final two-op ROM tail cursor");
    }

    assert!(
        machine
            .advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(tail_cursor, 2)
            .is_block_end()
    );
    assert!(!machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn active_tail_cursor_view_can_use_instruction_step_fallthrough_without_rereading_current_pc() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THIRD_INSTRUCTION_ADDRESS + 8))
        .unwrap();
    let active_tail_cursor = machine
        .active_arm7tdmi_block_tail_cursor_for_sequential_fallthrough(&first_instruction_step)
        .expect("expected an active tail cursor from the first instruction fallthrough");

    assert_eq!(active_tail_cursor.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(active_tail_cursor.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(active_tail_cursor.decoded_instruction().raw_opcode_bits, ARM_ADD_R1_OPCODE);
}

#[test]
fn active_tail_cursor_view_rejects_mismatched_execution_address() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THIRD_INSTRUCTION_ADDRESS + 8))
        .unwrap();

    assert!(
        machine
            .active_arm7tdmi_block_tail_cursor_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn active_tail_cursor_view_rejects_mismatched_execution_mode() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)
        })
        .unwrap();

    assert!(
        machine
            .active_arm7tdmi_block_tail_cursor_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn thumb_literal_load_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_thumb_register_then_literal_ewram_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb literal load to prove a direct-safe EWRAM word surface");

    assert_eq!(direct_safe_plan.memory_plan_kind(), GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad);
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), THUMB_LITERAL_EWRAM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_LITERAL_EWRAM_DATA_ADDRESS - 0x0200_0000,
        })
    );

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected EWRAM literal load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(region_flags.timing_sensitive());
    let code_generation_stamp = region_facts
        .code_generation_stamp()
        .expect("expected work RAM proof to carry code generation facts");
    assert_eq!(code_generation_stamp.arm_generation(), 1);
    assert_eq!(code_generation_stamp.thumb_generation(), 1);
    assert_eq!(region_facts.timing_generation(), 0);
}

#[test]
fn thumb_literal_load_memory_plan_proves_direct_safe_rom_word_surface() {
    let mut machine = build_thumb_rom_register_then_literal_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_ROM_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb literal load to prove a direct-safe ROM word surface");

    assert_eq!(direct_safe_plan.memory_plan_kind(), GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad);
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), THUMB_ROM_LITERAL_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Rom {
            cartridge_local_address: THUMB_ROM_LITERAL_DATA_ADDRESS - 0x0800_0000,
        })
    );

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected ROM literal load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(region_flags.timing_sensitive());
    assert!(region_facts.code_generation_stamp().is_none());
    assert_eq!(region_facts.timing_generation(), 0);
}

#[test]
fn thumb_immediate_byte_load_memory_plan_proves_direct_safe_rom_byte_surface() {
    let mut machine = build_thumb_rom_register_then_immediate_byte_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_ROM_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset byte load to prove a direct-safe ROM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), THUMB_ROM_BYTE_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Rom {
            cartridge_local_address: THUMB_ROM_BYTE_DATA_ADDRESS - 0x0800_0000,
        })
    );
}

#[test]
fn thumb_immediate_load_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_thumb_register_then_immediate_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 4);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset load to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_immediate_byte_load_memory_plan_proves_direct_safe_ewram_byte_surface() {
    let mut machine =
        build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDRB_R1_R2_IMMEDIATE_OPCODE, THUMB_DATA_ADDRESS - 7, 0x2468_ACE0);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset byte load to prove a direct-safe EWRAM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_ewram_halfword_surface() {
    let mut machine =
        build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE, THUMB_DATA_ADDRESS - 14, 0x2468_ACE0);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe EWRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_dispstat_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_dispstat_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe DISPSTAT halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), DISPSTAT_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(direct_safe_plan.load_surface(), Some(GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword));
    assert!(direct_safe_plan.requires_runtime_flush_after_read());

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected DISPSTAT load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
    assert!(region_facts.code_generation_stamp().is_none());
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_vcount_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_vcount_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe VCOUNT halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), VCOUNT_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(direct_safe_plan.load_surface(), Some(GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword));
    assert!(direct_safe_plan.requires_runtime_flush_after_read());

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected VCOUNT load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
    assert!(region_facts.code_generation_stamp().is_none());
}

#[test]
fn thumb_immediate_byte_load_memory_plan_proves_direct_safe_vcount_byte_surface() {
    let mut machine = build_thumb_register_then_immediate_vcount_byte_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset byte load to prove a direct-safe VCOUNT byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), VCOUNT_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::IoByte {
            local_address: GBA_IO_REGISTER_VCOUNT_OFFSET,
        })
    );
    assert!(direct_safe_plan.requires_runtime_flush_after_read());
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_waitcnt_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_waitcnt_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe WAITCNT halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), WAITCNT_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(direct_safe_plan.load_surface(), Some(GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword));
    assert!(!direct_safe_plan.requires_runtime_flush_after_read());

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected WAITCNT load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
    assert!(region_facts.code_generation_stamp().is_none());
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_ime_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_ime_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe IME halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), IME_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(direct_safe_plan.load_surface(), Some(GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword));
    assert!(!direct_safe_plan.requires_runtime_flush_after_read());

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected IME load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
    assert!(region_facts.code_generation_stamp().is_none());
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_ie_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_ie_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe IE halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), IE_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(direct_safe_plan.load_surface(), Some(GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword));
    assert!(!direct_safe_plan.requires_runtime_flush_after_read());

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected IE load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
    assert!(region_facts.code_generation_stamp().is_none());
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_keyinput_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_keyinput_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe KEYINPUT halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), KEYINPUT_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(direct_safe_plan.load_surface(), Some(GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword));
    assert!(!direct_safe_plan.requires_runtime_flush_after_read());

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected KEYINPUT load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.direct_write());
    assert!(!region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
    assert!(region_facts.code_generation_stamp().is_none());
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_proves_direct_safe_dma_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_dma_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword load to prove a direct-safe DMA halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), DMA3DAD_LO_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword {
            local_address: GBA_IO_REGISTER_DMA3DAD_LO_OFFSET,
        })
    );
    assert!(!direct_safe_plan.requires_runtime_flush_after_read());
}

#[test]
fn thumb_immediate_word_load_memory_plan_proves_direct_safe_dma_word_surface() {
    let mut machine = build_thumb_register_then_immediate_dma_word_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset word load to prove a direct-safe DMA word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), DMA3DAD_LO_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::IoDmaWord {
            local_address: GBA_IO_REGISTER_DMA3DAD_LO_OFFSET,
        })
    );
    assert!(!direct_safe_plan.requires_runtime_flush_after_read());
}

#[test]
fn thumb_immediate_load_memory_plan_rejects_unaligned_word_address() {
    let mut machine = build_thumb_register_then_immediate_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 3);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn thumb_immediate_halfword_load_memory_plan_rejects_unaligned_halfword_address() {
    let mut machine =
        build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE, THUMB_DATA_ADDRESS - 13, 0x2468_ACE0);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn thumb_register_offset_load_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 8, 8);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset load to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_register_offset_byte_load_memory_plan_proves_direct_safe_ewram_byte_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
        THUMB_LDRB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        THUMB_DATA_ADDRESS - 9,
        9,
        0xA5A5_2468,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset byte load to prove a direct-safe EWRAM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_register_offset_signed_byte_load_memory_plan_proves_direct_safe_ewram_byte_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
        THUMB_LDRSB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        THUMB_DATA_ADDRESS - 9,
        11,
        0xA5A5_2468,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset signed byte load to prove a direct-safe EWRAM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS + 2);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS + 2 - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_register_offset_halfword_load_memory_plan_proves_direct_safe_ewram_halfword_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
        THUMB_LDRH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        THUMB_DATA_ADDRESS - 10,
        10,
        0xA5A5_2468,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset halfword load to prove a direct-safe EWRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_register_offset_signed_halfword_load_memory_plan_proves_direct_safe_ewram_halfword_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
        THUMB_LDRSH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        THUMB_DATA_ADDRESS - 10,
        12,
        0xA5A5_2468,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset signed halfword load to prove a direct-safe EWRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS + 2);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS + 2 - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_register_offset_load_memory_plan_rejects_unaligned_word_address() {
    let mut machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 8, 9);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn thumb_immediate_store_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_thumb_register_then_immediate_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 4);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset store to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );

    let region_facts = direct_safe_plan
        .store_region_facts()
        .expect("expected EWRAM immediate store proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(!region_flags.direct_read());
    assert!(!region_flags.side_effect_free_read());
    assert!(region_flags.direct_write());
    assert!(region_flags.side_effect_free_write());
    assert!(region_flags.invalidates_code_on_write());
    assert!(region_flags.timing_sensitive());
    let code_generation_stamp = region_facts
        .code_generation_stamp()
        .expect("expected work RAM proof to carry code generation facts");
    assert_eq!(code_generation_stamp.arm_generation(), 1);
    assert_eq!(code_generation_stamp.thumb_generation(), 1);
    assert_eq!(region_facts.timing_generation(), 0);
}

#[test]
fn thumb_immediate_store_memory_plan_proves_direct_safe_vram_word_surface() {
    let mut machine = build_thumb_register_then_immediate_ewram_store_block_test_machine(THUMB_VRAM_DATA_ADDRESS - 4);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset store to prove a direct-safe VRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), THUMB_VRAM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Vram {
            address: THUMB_VRAM_DATA_ADDRESS,
        })
    );

    let region_facts = direct_safe_plan
        .store_region_facts()
        .expect("expected VRAM immediate store proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_write());
    assert!(region_flags.side_effect_free_write());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
}

#[test]
fn arm_halfword_load_memory_plan_proves_direct_safe_vram_halfword_surface() {
    let mut machine = build_arm_register_then_immediate_ewram_halfword_load_block_test_machine(ARM_LDRSH_R1_FROM_R0_OPCODE, THUMB_VRAM_DATA_ADDRESS);
    write_halfword(&mut machine, THUMB_VRAM_DATA_ADDRESS, 0x70F0);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM signed halfword load to prove a direct-safe VRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), THUMB_VRAM_DATA_ADDRESS);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Vram {
            address: THUMB_VRAM_DATA_ADDRESS,
        })
    );

    let region_facts = direct_safe_plan
        .load_region_facts()
        .expect("expected VRAM halfword load proof to carry region facts");
    let region_flags = region_facts.flags();
    assert!(region_flags.direct_read());
    assert!(region_flags.side_effect_free_read());
    assert!(!region_flags.invalidates_code_on_write());
    assert!(!region_flags.timing_sensitive());
}

#[test]
fn arm_signed_halfword_load_memory_plan_proves_direct_safe_unaligned_ewram_surface() {
    let unaligned_load_address = ARM_HALFWORD_DATA_ADDRESS + 1;
    let mut machine = build_arm_register_then_immediate_ewram_halfword_load_block_test_machine(ARM_LDRSH_R1_FROM_R0_OPCODE, unaligned_load_address);
    write_halfword(&mut machine, ARM_HALFWORD_DATA_ADDRESS, 0x80F0);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the unaligned ARM signed halfword load to prove an aligned direct-safe EWRAM surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), unaligned_load_address);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: ARM_HALFWORD_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_halfword_store_memory_plan_proves_direct_safe_palette_and_oam_surfaces() {
    let mut palette_machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, ARM_PALETTE_DATA_ADDRESS);
    let mut oam_machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, ARM_OAM_DATA_ADDRESS);

    palette_machine.execute_next_arm7tdmi_instruction().unwrap();
    oam_machine.execute_next_arm7tdmi_instruction().unwrap();

    let palette_plan = palette_machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM halfword store to prove a direct-safe palette surface");
    let oam_plan = oam_machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM halfword store to prove a direct-safe OAM surface");

    assert_eq!(
        palette_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Palette {
            address: ARM_PALETTE_DATA_ADDRESS,
        })
    );
    assert_eq!(
        oam_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Oam { address: ARM_OAM_DATA_ADDRESS })
    );
    assert!(
        !palette_plan
            .store_region_facts()
            .unwrap()
            .flags()
            .timing_sensitive()
    );
    assert!(
        !oam_plan
            .store_region_facts()
            .unwrap()
            .flags()
            .timing_sensitive()
    );
}

#[test]
fn direct_safe_ewram_load_proof_rejects_stale_waitstate_timing_generation() {
    let mut machine = build_thumb_register_then_immediate_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 4);

    let proof = machine
        .prove_direct_safe_load_region(THUMB_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap()
        .expect("expected direct-safe EWRAM load proof");

    assert!(machine.direct_safe_load_proof_is_current(&proof).unwrap());

    write_halfword(&mut machine, 0x0400_0000 + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);

    assert!(!machine.direct_safe_load_proof_is_current(&proof).unwrap());
}

#[test]
fn direct_safe_rom_load_proof_rejects_stale_waitstate_timing_generation() {
    let mut machine = build_thumb_rom_register_then_literal_load_block_test_machine();

    let proof = machine
        .prove_direct_safe_load_region(THUMB_ROM_LITERAL_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap()
        .expect("expected direct-safe ROM load proof");

    assert!(machine.direct_safe_load_proof_is_current(&proof).unwrap());

    write_halfword(&mut machine, 0x0400_0000 + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);

    assert!(!machine.direct_safe_load_proof_is_current(&proof).unwrap());
}

#[test]
fn direct_safe_iwram_load_proof_survives_waitstate_timing_generation_change() {
    let mut machine = GbaMachine::new().unwrap();
    let iwram_data_address = 0x0300_1000;
    write_word(&mut machine, iwram_data_address, 0x1234_5678);

    let proof = machine
        .prove_direct_safe_load_region(iwram_data_address, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap()
        .expect("expected direct-safe IWRAM load proof");

    assert!(machine.direct_safe_load_proof_is_current(&proof).unwrap());

    write_halfword(&mut machine, 0x0400_0000 + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);

    assert!(machine.direct_safe_load_proof_is_current(&proof).unwrap());
}

#[test]
fn direct_safe_block_memory_plan_rejects_stale_carried_rom_load_proof() {
    let mut machine = build_thumb_rom_register_then_literal_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_ROM_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected Thumb literal ROM load to prove a direct-safe memory plan");

    assert!(direct_safe_plan.proof_is_current(&machine).unwrap());

    write_halfword(&mut machine, 0x0400_0000 + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);

    assert!(!direct_safe_plan.proof_is_current(&machine).unwrap());
}

#[test]
fn direct_safe_ewram_store_proof_rejects_stale_work_ram_code_generation() {
    let mut machine = build_thumb_register_then_immediate_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 4);

    let proof = machine
        .prove_direct_safe_store_region(THUMB_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap()
        .expect("expected direct-safe EWRAM store proof");

    assert!(machine.direct_safe_store_proof_is_current(&proof).unwrap());

    machine.invalidate_arm7tdmi_decode_cache_for_work_ram_write(THUMB_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word);

    assert!(!machine.direct_safe_store_proof_is_current(&proof).unwrap());
}

#[test]
fn thumb_immediate_byte_store_memory_plan_proves_direct_safe_ewram_byte_surface() {
    let mut machine = build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
        THUMB_STRB_R1_R2_IMMEDIATE_OPCODE,
        THUMB_DATA_ADDRESS - 7,
        0x55AA_1234,
        0xCAFE_BABE,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset byte store to prove a direct-safe EWRAM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_immediate_halfword_store_memory_plan_proves_direct_safe_ewram_halfword_surface() {
    let mut machine = build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
        THUMB_STRH_R1_R2_IMMEDIATE_OPCODE,
        THUMB_DATA_ADDRESS - 14,
        0x55AA_1234,
        0xCAFE_BABE,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb immediate-offset halfword store to prove a direct-safe EWRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_immediate_halfword_store_memory_plan_rejects_unaligned_halfword_address() {
    let mut machine = build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
        THUMB_STRH_R1_R2_IMMEDIATE_OPCODE,
        THUMB_DATA_ADDRESS - 13,
        0x55AA_1234,
        0xCAFE_BABE,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn thumb_register_offset_store_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 8, 8);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset store to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_register_offset_byte_store_memory_plan_proves_direct_safe_ewram_byte_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
        THUMB_STRB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        THUMB_DATA_ADDRESS - 9,
        9,
        0xAA55_5678,
        0xCAFE_BABE,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset byte store to prove a direct-safe EWRAM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_register_offset_halfword_store_memory_plan_proves_direct_safe_ewram_halfword_surface() {
    let mut machine = build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
        THUMB_STRH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        THUMB_DATA_ADDRESS - 10,
        10,
        0xAA55_5678,
        0xCAFE_BABE,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the Thumb register-offset halfword store to prove a direct-safe EWRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), THUMB_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: THUMB_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_immediate_load_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM immediate load to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), ARM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: ARM_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_immediate_byte_load_memory_plan_proves_direct_safe_ewram_byte_surface() {
    let mut machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDRB_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM immediate byte load to prove a direct-safe EWRAM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), ARM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: ARM_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_pc_literal_load_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_arm_register_then_pc_literal_ewram_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM PC-literal load to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), ARM_PC_LITERAL_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: ARM_PC_LITERAL_DATA_ADDRESS - 0x0200_0000,
        })
    );
    assert!(direct_safe_plan.base_writeback().is_none());
}

#[test]
fn arm_immediate_load_memory_plan_rejects_unaligned_word_address() {
    let mut machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS + 1);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn arm_immediate_load_memory_plan_rejects_condition_failed_opcode() {
    let mut machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_EQ_LDR_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn direct_safe_arm_condition_failed_immediate_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_EQ_LDR_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_EQ_LDR_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the condition-failed ARM load as a fast skipped instruction"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_performance_counters()
            .direct_safe_memory_plan_missing_reason_counts()[GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::ConditionFailed.index()],
        0
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn arm_register_offset_load_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM register-offset load to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), ARM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: ARM_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_register_offset_byte_load_memory_plan_proves_direct_safe_ewram_byte_surface() {
    let mut machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDRB_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM register-offset byte load to prove a direct-safe EWRAM byte surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Byte);
    assert_eq!(direct_safe_plan.address(), ARM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.load_surface(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
            local_address: ARM_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_register_offset_load_memory_plan_rejects_unaligned_word_address() {
    let mut machine = build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS, 1);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn arm_register_offset_load_memory_plan_rejects_condition_failed_opcode() {
    let mut machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_EQ_LDR_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn arm_immediate_store_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine = build_arm_register_then_immediate_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_OPCODE, ARM_DATA_ADDRESS);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM immediate store to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), ARM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: ARM_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_register_offset_store_memory_plan_proves_direct_safe_ewram_word_surface() {
    let mut machine =
        build_arm_register_then_register_offset_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM register-offset store to prove a direct-safe EWRAM word surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Word);
    assert_eq!(direct_safe_plan.address(), ARM_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: ARM_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_halfword_immediate_store_memory_plan_proves_direct_safe_ewram_halfword_surface() {
    let mut machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, ARM_HALFWORD_DATA_ADDRESS);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM immediate halfword store to prove a direct-safe EWRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), ARM_HALFWORD_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: ARM_HALFWORD_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_halfword_immediate_store_memory_plan_proves_direct_safe_unaligned_ewram_surface() {
    let unaligned_store_address = ARM_HALFWORD_DATA_ADDRESS + 1;
    let mut machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, unaligned_store_address);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the unaligned ARM immediate halfword store to prove an aligned direct-safe EWRAM surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), unaligned_store_address);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: ARM_HALFWORD_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn arm_halfword_register_offset_store_memory_plan_proves_direct_safe_ewram_halfword_surface() {
    let mut machine = build_arm_register_then_register_offset_ewram_halfword_store_block_test_machine(
        ARM_STRH_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE,
        ARM_HALFWORD_DATA_ADDRESS - 4,
        4,
    );

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    let direct_safe_plan = machine
        .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
        .unwrap()
        .expect("expected the ARM register-offset halfword store to prove a direct-safe EWRAM halfword surface");

    assert_eq!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
    );
    assert_eq!(direct_safe_plan.access_width(), Arm7tdmiMemoryAccessWidth::Halfword);
    assert_eq!(direct_safe_plan.address(), ARM_HALFWORD_DATA_ADDRESS);
    assert_eq!(direct_safe_plan.destination_register_index(), 1);
    assert_eq!(
        direct_safe_plan.store_surface(),
        Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
            local_address: ARM_HALFWORD_DATA_ADDRESS - 0x0200_0000,
        })
    );
}

#[test]
fn thumb_literal_load_memory_plan_rejects_io_surface() {
    let mut machine = build_thumb_iwram_register_then_literal_io_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_IWRAM_IO_PROOF_FIRST_INSTRUCTION_ADDRESS);
    assert!(
        machine
            .prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution()
            .unwrap()
            .is_none()
    );
}

#[test]
fn runtime_safe_tail_count_exposes_direct_safe_memory_plan_ops() {
    let mut machine = build_arm_register_then_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(machine.runtime_safe_active_arm7tdmi_block_tail_op_count_for_test(), 2);

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_LDR_R1_FROM_R0_OPCODE);
    assert_eq!(machine.runtime_safe_active_arm7tdmi_block_tail_op_count_for_test(), 1);
}

#[test]
fn single_runtime_safe_tail_op_uses_the_local_loop() {
    let mut machine = build_arm_register_then_load_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(machine.runtime_safe_active_arm7tdmi_block_tail_op_count_for_test(), 1);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count(), 0);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_count(), 0);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count(), 0);

    let mut step_outcome = GbaMachineStepOutcome::default();
    machine.step_into(4, &mut step_outcome).unwrap();

    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count(), 1);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_count(), 1);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count(), 1);
    assert_eq!(machine.arm7tdmi_register_only_cached_execution_count(), 1);
    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
}

#[test]
fn standard_cached_register_only_entry_uses_register_only_executor() {
    let mut machine = build_arm_work_ram_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = machine.arm7tdmi_performance_counters();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_ADD_R0_OPCODE);
    assert_eq!(performance_counters.register_only_cached_instruction_count(), 1);
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn standard_cached_condition_failed_branch_entry_skips_generic_dispatch() {
    let mut machine = build_arm_condition_failed_branch_entry_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = machine.arm7tdmi_performance_counters();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_EQ_BRANCH_OPCODE);
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
}

#[test]
fn standard_cached_condition_failed_arm_memory_entry_skips_generic_dispatch() {
    let mut machine = build_arm_condition_failed_memory_entry_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = machine.arm7tdmi_performance_counters();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_EQ_LDR_R1_FROM_R0_OPCODE);
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_eq!(performance_counters.direct_safe_memory_plan_instruction_count(), 1);
}

#[test]
fn standard_cached_direct_safe_arm_memory_entry_skips_generic_dispatch() {
    let mut generic_machine = build_arm_word_load_block_test_machine();
    let mut fast_machine = build_arm_word_load_block_test_machine();
    generic_machine.set_execution_diagnostics_enabled(true);
    fast_machine.set_execution_diagnostics_enabled(false);
    fast_machine.set_arm7tdmi_performance_counters_enabled(true);
    fast_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let fast_first_instruction_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = fast_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_first_instruction_step, fast_first_instruction_step);
    assert_eq!(fast_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(fast_first_instruction_step.opcode_bits(), ARM_LDR_R1_FROM_R0_OPCODE);
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_eq!(performance_counters.direct_safe_memory_plan_instruction_count(), 1);
    assert!(fast_machine.arm7tdmi_has_active_block_cursor());
    assert_runtime_visible_machine_state_matches(&generic_machine, &fast_machine);
}

#[test]
fn standard_cached_direct_safe_arm_block_transfer_entry_skips_generic_dispatch() {
    let mut generic_machine = build_arm_load_multiple_entry_block_test_machine(ARM_DATA_ADDRESS);
    let mut fast_machine = build_arm_load_multiple_entry_block_test_machine(ARM_DATA_ADDRESS);
    generic_machine.set_execution_diagnostics_enabled(true);
    fast_machine.set_execution_diagnostics_enabled(false);
    fast_machine.set_arm7tdmi_performance_counters_enabled(true);
    fast_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let fast_first_instruction_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = fast_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_first_instruction_step, fast_first_instruction_step);
    assert_eq!(fast_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(fast_first_instruction_step.opcode_bits(), ARM_LDMIA_R0_WRITEBACK_R1_R3_OPCODE);
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_eq!(performance_counters.direct_safe_memory_plan_instruction_count(), 1);
    assert!(fast_machine.arm7tdmi_has_active_block_cursor());
    assert_runtime_visible_machine_state_matches(&generic_machine, &fast_machine);
}

#[test]
fn standard_cached_direct_safe_thumb_memory_entry_skips_generic_dispatch() {
    let mut generic_machine = build_thumb_word_load_block_test_machine();
    let mut fast_machine = build_thumb_word_load_block_test_machine();
    generic_machine.set_execution_diagnostics_enabled(true);
    fast_machine.set_execution_diagnostics_enabled(false);
    fast_machine.set_arm7tdmi_performance_counters_enabled(true);
    fast_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let fast_first_instruction_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = fast_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_first_instruction_step, fast_first_instruction_step);
    assert_eq!(fast_first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(fast_first_instruction_step.opcode_bits(), u32::from(THUMB_LDR_R1_R2_IMMEDIATE_OPCODE));
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_eq!(performance_counters.direct_safe_memory_plan_instruction_count(), 1);
    assert!(fast_machine.arm7tdmi_has_active_block_cursor());
    assert_runtime_visible_machine_state_matches(&generic_machine, &fast_machine);
}

#[test]
fn standard_cached_direct_safe_thumb_block_transfer_entry_skips_generic_dispatch() {
    let mut generic_machine = build_thumb_load_multiple_entry_block_test_machine(THUMB_DATA_ADDRESS);
    let mut fast_machine = build_thumb_load_multiple_entry_block_test_machine(THUMB_DATA_ADDRESS);
    generic_machine.set_execution_diagnostics_enabled(true);
    fast_machine.set_execution_diagnostics_enabled(false);
    fast_machine.set_arm7tdmi_performance_counters_enabled(true);
    fast_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let fast_first_instruction_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = fast_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_first_instruction_step, fast_first_instruction_step);
    assert_eq!(fast_first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(fast_first_instruction_step.opcode_bits(), u32::from(THUMB_LDMIA_R2_R0_R1_OPCODE));
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_eq!(performance_counters.direct_safe_memory_plan_instruction_count(), 1);
    assert!(fast_machine.arm7tdmi_has_active_block_cursor());
    assert_runtime_visible_machine_state_matches(&generic_machine, &fast_machine);
}

#[test]
fn standard_cached_taken_branch_entry_skips_generic_dispatch() {
    let mut generic_machine = build_arm_taken_branch_entry_block_test_machine();
    let mut fast_machine = build_arm_taken_branch_entry_block_test_machine();
    generic_machine.set_execution_diagnostics_enabled(true);
    fast_machine.set_execution_diagnostics_enabled(false);
    fast_machine.set_arm7tdmi_performance_counters_enabled(true);
    fast_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let fast_first_instruction_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = fast_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_first_instruction_step, fast_first_instruction_step);
    assert_eq!(fast_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(fast_first_instruction_step.opcode_bits(), ARM_BRANCH_TO_SECOND_INSTRUCTION_OPCODE);
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_runtime_visible_machine_state_matches(&generic_machine, &fast_machine);
}

#[test]
fn standard_cached_taken_thumb_branch_entry_skips_generic_dispatch() {
    let mut generic_machine = build_thumb_taken_branch_entry_block_test_machine();
    let mut fast_machine = build_thumb_taken_branch_entry_block_test_machine();
    generic_machine.set_execution_diagnostics_enabled(true);
    fast_machine.set_execution_diagnostics_enabled(false);
    fast_machine.set_arm7tdmi_performance_counters_enabled(true);
    fast_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let fast_first_instruction_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = fast_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_first_instruction_step, fast_first_instruction_step);
    assert_eq!(fast_first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(fast_first_instruction_step.opcode_bits(), u32::from(THUMB_BRANCH_TO_THIRD_INSTRUCTION_OPCODE));
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_runtime_visible_machine_state_matches(&generic_machine, &fast_machine);
}

#[test]
fn standard_cached_thumb_register_control_transfer_entry_skips_generic_dispatch() {
    let mut generic_machine = build_thumb_register_control_transfer_entry_block_test_machine();
    let mut fast_machine = build_thumb_register_control_transfer_entry_block_test_machine();
    generic_machine.set_execution_diagnostics_enabled(true);
    fast_machine.set_execution_diagnostics_enabled(false);
    fast_machine.set_arm7tdmi_performance_counters_enabled(true);
    fast_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let fast_first_instruction_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();
    let performance_counters = fast_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_first_instruction_step, fast_first_instruction_step);
    assert_eq!(fast_first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(fast_first_instruction_step.opcode_bits(), u32::from(THUMB_MOV_PC_R8_OPCODE));
    assert_eq!(performance_counters.generic_cached_dispatch_instruction_count(), 0);
    assert_runtime_visible_machine_state_matches(&generic_machine, &fast_machine);
}

#[test]
fn arm_work_ram_machine_write_invalidates_the_active_block_cursor_before_the_next_instruction() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    machine
        .store_machine_work_ram_value(
            GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqScratchWordsClear,
            THIRD_INSTRUCTION_ADDRESS,
            emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Word,
            ARM_ADD_R2_REPLACEMENT_OPCODE,
        )
        .unwrap();

    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R1_OPCODE);
    assert_eq!(third_instruction_step.instruction_address(), THIRD_INSTRUCTION_ADDRESS);
}

#[test]
fn arm_work_ram_machine_write_to_unrelated_page_preserves_the_active_block_cursor() {
    let mut machine = build_arm_work_ram_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    machine
        .store_machine_work_ram_value(
            GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqScratchWordsClear,
            ARM_DATA_ADDRESS,
            emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Word,
            0x1234_5678,
        )
        .unwrap();

    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R1_OPCODE);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn step_budget_executes_active_block_tail_as_a_burst() {
    let mut machine = build_arm_work_ram_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(machine.arm7tdmi_active_block_burst_execution_count(), 0);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_fast_execution_count(), 0);
    assert_eq!(machine.arm7tdmi_register_only_cached_execution_count(), 0);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count(), 0);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count(), 0);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_count(), 0);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count(), 0);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    assert!(machine.arm7tdmi_performance_counters().enabled());
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .register_only_cached_instruction_count(),
        0
    );

    let mut step_outcome = GbaMachineStepOutcome::default();
    machine.step_into(64, &mut step_outcome).unwrap();
    let performance_counters = machine.arm7tdmi_performance_counters();

    assert!(
        machine.arm7tdmi_active_block_burst_execution_count() >= 1,
        "expected at least one direct block-tail execution, saw burst_count={} and executed_instruction_count={}",
        machine.arm7tdmi_active_block_burst_execution_count(),
        step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert!(
        machine.arm7tdmi_runtime_safe_active_block_fast_execution_count() >= 1,
        "expected at least one fence-proven block-tail execution, saw fast_count={} and executed_instruction_count={}",
        machine.arm7tdmi_runtime_safe_active_block_fast_execution_count(),
        step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert!(
        machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count() >= 2,
        "expected at least two runtime-safe tail instructions through the local loop, saw loop_count={} and executed_instruction_count={}",
        machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count(),
        step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert!(
        machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count() < machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count(),
        "expected block-tail active cycles to flush less often than looped instructions, saw flush_count={} and loop_count={}",
        machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count(),
        machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count()
    );
    assert!(
        machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
        "expected at least one runtime-safe active-tail runtime flush to reuse the block-owned quiet-window proof"
    );
    assert!(
        machine.arm7tdmi_register_only_cached_block_run_instruction_count() >= 2,
        "expected a multi-instruction register-only block run, saw run_count={} and run_instruction_count={}",
        machine.arm7tdmi_register_only_cached_block_run_count(),
        machine.arm7tdmi_register_only_cached_block_run_instruction_count()
    );
    assert_eq!(
        machine.arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count(),
        machine.arm7tdmi_register_only_cached_block_run_count()
    );
    assert!(
        machine.arm7tdmi_register_only_cached_execution_count() >= 1,
        "expected at least one register-only cached entry execution, saw register_only_count={} and executed_instruction_count={}",
        machine.arm7tdmi_register_only_cached_execution_count(),
        step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert!(
        performance_counters.active_block_tail_cursor_lookup_count() >= 1,
        "expected the profile counters to observe active-tail cursor lookup"
    );
    assert!(
        performance_counters.active_block_tail_cursor_hit_count() >= 1,
        "expected the profile counters to observe active-tail cursor hits"
    );
    assert!(
        performance_counters.register_only_cached_instruction_count() >= 1,
        "expected the profile counters to observe register-only cached instructions"
    );
    assert!(
        performance_counters.register_only_cached_block_run_instruction_count() >= 2,
        "expected the profile counters to observe a multi-instruction register-only run"
    );
    assert!(
        performance_counters.runtime_quiet_window_query_count() >= 1,
        "expected the profile counters to observe runtime quiet-window queries"
    );
    assert!(
        performance_counters.proven_eventless_runtime_flush_count() >= 1,
        "expected the profile counters to observe proven eventless runtime flushes"
    );
    assert_eq!(
        performance_counters.fallback_reason_count(GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled),
        0
    );
    machine.reset_arm7tdmi_performance_counters();
    let reset_performance_counters = machine.arm7tdmi_performance_counters();
    assert!(reset_performance_counters.enabled());
    assert_eq!(reset_performance_counters.register_only_cached_instruction_count(), 0);
    assert!(step_outcome.executed_arm7tdmi_instruction_count() >= 2);
}

#[test]
fn register_only_active_tail_overrun_reuses_carried_runtime_proof() {
    let mut machine = build_arm_work_ram_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let mut step_outcome = GbaMachineStepOutcome::default();
    machine.step_into(2, &mut step_outcome).unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_count(), 1);
    assert_eq!(machine.arm7tdmi_register_only_cached_block_run_instruction_count(), 1);
    assert!(machine.arm7tdmi_cycle_overrun > 0);
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 1);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 1);
    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count(), 1);

    let overrun_cycle_count = machine.arm7tdmi_cycle_overrun;
    machine.reset_arm7tdmi_performance_counters();
    let mut overrun_step_outcome = GbaMachineStepOutcome::default();
    machine
        .step_into(overrun_cycle_count, &mut overrun_step_outcome)
        .unwrap();
    let overrun_performance_counters = machine.arm7tdmi_performance_counters();

    assert_eq!(overrun_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_cycle_overrun, 0);
    assert_eq!(overrun_performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(overrun_performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(overrun_performance_counters.proven_eventless_runtime_flush_count(), 1);
}

#[test]
fn runtime_safe_tail_uses_register_only_cached_entry_for_program_status_reads() {
    let mut machine = build_arm_program_status_read_tail_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    let expected_program_status_register_bits = machine
        .arm7tdmi_register_file()
        .program_status_register()
        .bits();
    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(machine.arm7tdmi_register_only_cached_execution_count(), 0);

    let mut step_outcome = GbaMachineStepOutcome::default();
    machine.step_into(64, &mut step_outcome).unwrap();

    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        expected_program_status_register_bits
    );
    assert!(
        machine.arm7tdmi_register_only_cached_execution_count() >= 2,
        "expected the MRS tail op and a neighboring register-only op to use the cached entry, saw register_only_count={} and executed_instruction_count={}",
        machine.arm7tdmi_register_only_cached_execution_count(),
        step_outcome.executed_arm7tdmi_instruction_count()
    );
}

#[test]
fn runtime_safe_tail_uses_register_only_cached_entry_for_program_status_flag_writes() {
    let mut machine = build_arm_program_status_flag_write_tail_block_test_machine();
    machine.set_execution_diagnostics_enabled(false);
    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(machine.arm7tdmi_register_only_cached_execution_count(), 0);

    let mut step_outcome = GbaMachineStepOutcome::default();
    machine.step_into(64, &mut step_outcome).unwrap();

    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert!(
        machine.arm7tdmi_register_only_cached_execution_count() >= 2,
        "expected the MSR flag tail op and a neighboring register-only op to use the cached entry, saw register_only_count={} and executed_instruction_count={}",
        machine.arm7tdmi_register_only_cached_execution_count(),
        step_outcome.executed_arm7tdmi_instruction_count()
    );
}

#[test]
fn register_only_cached_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_program_status_read_tail_block_test_machine();
    let mut cached_machine = build_arm_program_status_read_tail_block_test_machine();
    cached_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let cached_first_instruction_step = cached_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, cached_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_register_only_cached_execution_count(), 0);
    assert_eq!(cached_machine.arm7tdmi_register_only_cached_execution_count(), 0);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut cached_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    cached_machine.step_into(64, &mut cached_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_register_only_cached_execution_count(), 0);
    assert!(
        cached_machine.arm7tdmi_register_only_cached_execution_count() >= 2,
        "expected the cached machine to use the split register-only entry, saw register_only_count={}",
        cached_machine.arm7tdmi_register_only_cached_execution_count()
    );
    assert_eq!(generic_step_outcome, cached_step_outcome);
    assert_runtime_visible_machine_state_matches(&generic_machine, &cached_machine);
}

#[test]
fn thumb_data_processing_effect_tape_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_data_processing_tail_block_test_machine();
    let mut effect_tape_machine = build_thumb_data_processing_tail_block_test_machine();
    effect_tape_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let effect_tape_first_instruction_step = effect_tape_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, effect_tape_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_register_only_cached_execution_count(), 0);
    assert_eq!(effect_tape_machine.arm7tdmi_register_only_cached_execution_count(), 0);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut effect_tape_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    effect_tape_machine
        .step_into(64, &mut effect_tape_step_outcome)
        .unwrap();

    assert_eq!(generic_machine.arm7tdmi_register_only_cached_execution_count(), 0);
    assert!(
        effect_tape_machine.arm7tdmi_register_only_cached_execution_count() >= 2,
        "expected the Thumb data-processing tail to run through the effect tape, saw register_only_count={}",
        effect_tape_machine.arm7tdmi_register_only_cached_execution_count()
    );
    assert_eq!(generic_step_outcome, effect_tape_step_outcome);
    assert_runtime_visible_machine_state_matches(&generic_machine, &effect_tape_machine);
}

#[test]
fn register_only_cached_flag_write_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_program_status_flag_write_tail_block_test_machine();
    let mut cached_machine = build_arm_program_status_flag_write_tail_block_test_machine();
    cached_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let cached_first_instruction_step = cached_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, cached_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_register_only_cached_execution_count(), 0);
    assert_eq!(cached_machine.arm7tdmi_register_only_cached_execution_count(), 0);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut cached_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    cached_machine.step_into(64, &mut cached_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_register_only_cached_execution_count(), 0);
    assert!(
        cached_machine.arm7tdmi_register_only_cached_execution_count() >= 2,
        "expected the cached machine to use the split register-only entry for MSR flags, saw register_only_count={}",
        cached_machine.arm7tdmi_register_only_cached_execution_count()
    );
    assert_eq!(generic_step_outcome, cached_step_outcome);
    assert_runtime_visible_machine_state_matches(&generic_machine, &cached_machine);
}

#[test]
fn direct_safe_arm_immediate_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM immediate load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x1357_9BDF
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_immediate_byte_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDRB_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDRB_R1_FROM_R0_OPCODE, ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM immediate byte load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_00DF
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_pc_literal_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_pc_literal_ewram_load_block_test_machine();
    let mut direct_machine = build_arm_register_then_pc_literal_ewram_load_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM PC-literal load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        ARM_PC_LITERAL_DATA_VALUE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_immediate_load_writeback_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_POST_INCREMENT_4_OPCODE, ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_immediate_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_POST_INCREMENT_4_OPCODE, ARM_DATA_ADDRESS);
    write_word(&mut generic_machine, ARM_DATA_ADDRESS + 4, 0x1357_9BDF);
    write_word(&mut direct_machine, ARM_DATA_ADDRESS + 4, 0x1357_9BDF);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an ARM immediate load with writeback through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x1357_9BDF
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_register_offset_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);
    let mut direct_machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM register-offset load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x1357_9BDF
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_register_offset_load_writeback_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_R3_POST_INCREMENT_OPCODE, ARM_DATA_ADDRESS, 4);
    let mut direct_machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDR_R1_FROM_R0_R3_POST_INCREMENT_OPCODE, ARM_DATA_ADDRESS, 4);
    write_word(&mut generic_machine, ARM_DATA_ADDRESS + 4, 0x1357_9BDF);
    write_word(&mut direct_machine, ARM_DATA_ADDRESS + 4, 0x1357_9BDF);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an ARM register-offset load with writeback through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x1357_9BDF
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_register_offset_byte_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDRB_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);
    let mut direct_machine =
        build_arm_register_then_register_offset_ewram_load_block_test_machine(ARM_LDRB_R1_FROM_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM register-offset byte load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_00DF
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_immediate_store_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_OPCODE, ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_immediate_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_OPCODE, ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM immediate store through the direct path"
    );
    assert_eq!(direct_machine.memory_map.read_word(ARM_DATA_ADDRESS).unwrap(), 0xA5A5_1234);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn contiguous_direct_safe_arm_immediate_store_tail_executes_past_store_effects() {
    let mut generic_machine = build_arm_register_then_two_immediate_ewram_store_block_test_machine(ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_two_immediate_ewram_store_block_test_machine(ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(16, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(16, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 2,
        "expected the direct-safe machine to execute at least two contiguous immediate-offset stores through the direct path"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 2,
        "expected the executable span tape to execute past a side-effect-free store when the following plan remains current"
    );
    assert_eq!(direct_machine.memory_map.read_word(ARM_DATA_ADDRESS).unwrap(), 0xA5A5_1234);
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(ARM_DATA_ADDRESS + 0x400)
            .unwrap(),
        0xA5A5_1234
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_register_offset_store_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine =
        build_arm_register_then_register_offset_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);
    let mut direct_machine =
        build_arm_register_then_register_offset_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE, ARM_DATA_ADDRESS - 4, 4);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM register-offset store through the direct path"
    );
    assert_eq!(direct_machine.memory_map.read_word(ARM_DATA_ADDRESS).unwrap(), 0xA5A5_1234);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_register_offset_store_writeback_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine =
        build_arm_register_then_register_offset_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_R3_POST_INCREMENT_OPCODE, ARM_DATA_ADDRESS, 4);
    let mut direct_machine =
        build_arm_register_then_register_offset_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_R3_POST_INCREMENT_OPCODE, ARM_DATA_ADDRESS, 4);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an ARM register-offset store with writeback through the direct path"
    );
    assert_eq!(direct_machine.memory_map.read_word(ARM_DATA_ADDRESS).unwrap(), 0xA5A5_1234);
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(ARM_DATA_ADDRESS + 4)
            .unwrap(),
        0xA5A5_1234
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_immediate_store_writeback_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_POST_INCREMENT_4_OPCODE, ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_immediate_ewram_store_block_test_machine(ARM_STR_R1_TO_R0_POST_INCREMENT_4_OPCODE, ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an ARM immediate store with writeback through the direct path"
    );
    assert_eq!(direct_machine.memory_map.read_word(ARM_DATA_ADDRESS).unwrap(), 0xA5A5_1234);
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(ARM_DATA_ADDRESS + 4)
            .unwrap(),
        0xA5A5_1234
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_immediate_halfword_load_writeback_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine =
        build_arm_register_then_immediate_ewram_halfword_load_block_test_machine(ARM_LDRH_R1_FROM_R0_POST_INCREMENT_2_OPCODE, ARM_HALFWORD_DATA_ADDRESS);
    let mut direct_machine =
        build_arm_register_then_immediate_ewram_halfword_load_block_test_machine(ARM_LDRH_R1_FROM_R0_POST_INCREMENT_2_OPCODE, ARM_HALFWORD_DATA_ADDRESS);
    write_halfword(&mut generic_machine, ARM_HALFWORD_DATA_ADDRESS + 2, 0x80F0);
    write_halfword(&mut direct_machine, ARM_HALFWORD_DATA_ADDRESS + 2, 0x80F0);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an ARM immediate halfword load with writeback through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_80F0
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_HALFWORD_DATA_ADDRESS + 4
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_unaligned_signed_halfword_load_tail_matches_generic_entry_runtime_state() {
    let unaligned_load_address = ARM_HALFWORD_DATA_ADDRESS + 1;
    let mut generic_machine = build_arm_register_then_immediate_ewram_halfword_load_block_test_machine(ARM_LDRSH_R1_FROM_R0_OPCODE, unaligned_load_address);
    let mut direct_machine = build_arm_register_then_immediate_ewram_halfword_load_block_test_machine(ARM_LDRSH_R1_FROM_R0_OPCODE, unaligned_load_address);
    write_halfword(&mut generic_machine, ARM_HALFWORD_DATA_ADDRESS, 0x80F0);
    write_halfword(&mut direct_machine, ARM_HALFWORD_DATA_ADDRESS, 0x80F0);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an unaligned ARM signed halfword load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xFFFF_FF80
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_halfword_immediate_store_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, ARM_HALFWORD_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, ARM_HALFWORD_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM immediate halfword store through the direct path"
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_halfword(ARM_HALFWORD_DATA_ADDRESS)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_unaligned_halfword_store_tail_matches_generic_entry_runtime_state() {
    let unaligned_store_address = ARM_HALFWORD_DATA_ADDRESS + 1;
    let mut generic_machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, unaligned_store_address);
    let mut direct_machine = build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_OPCODE, unaligned_store_address);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an unaligned ARM halfword store through the direct path"
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_halfword(ARM_HALFWORD_DATA_ADDRESS)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_immediate_ime_halfword_store_enters_span_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_immediate_ime_halfword_store_block_test_machine(0x0001, 0x0001, 0x0000);
    let mut direct_machine = build_arm_register_then_immediate_ime_halfword_store_block_test_machine(0x0001, 0x0001, 0x0000);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the ARM IME store through the safe IO active-tail path"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 1,
        "expected the ARM IME store to enter the direct-safe span path"
    );
    assert_eq!(read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_audio_halfword_store_replays_audio_timing_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_audio_halfword_store_block_test_machine();
    let mut direct_machine = build_arm_register_then_audio_halfword_store_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the ARM audio store through the safe IO active-tail path"
    );
    assert!(
        performance_counters.generic_runtime_flush_after_audio_replay_unsafe_count() == 0,
        "expected the replayed ARM audio store to stay on the replay-safe runtime path"
    );
    assert_eq!(
        read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET),
        read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET)
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_audio_byte_store_replays_audio_timing_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_audio_byte_store_block_test_machine();
    let mut direct_machine = build_thumb_register_then_audio_byte_store_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb audio byte store through the safe IO active-tail path"
    );
    assert_eq!(performance_counters.generic_runtime_flush_after_audio_replay_unsafe_count(), 0);
    assert_eq!(
        read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
        read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET)
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_immediate_halfword_store_writeback_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine =
        build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_POST_INCREMENT_2_OPCODE, ARM_HALFWORD_DATA_ADDRESS);
    let mut direct_machine =
        build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(ARM_STRH_R1_TO_R0_POST_INCREMENT_2_OPCODE, ARM_HALFWORD_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute an ARM immediate halfword store with writeback through the direct path"
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_halfword(ARM_HALFWORD_DATA_ADDRESS)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_halfword(ARM_HALFWORD_DATA_ADDRESS + 2)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_HALFWORD_DATA_ADDRESS + 4
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_halfword_register_offset_store_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_register_offset_ewram_halfword_store_block_test_machine(
        ARM_STRH_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE,
        ARM_HALFWORD_DATA_ADDRESS - 4,
        4,
    );
    let mut direct_machine = build_arm_register_then_register_offset_ewram_halfword_store_block_test_machine(
        ARM_STRH_R1_TO_R0_R3_REGISTER_OFFSET_OPCODE,
        ARM_HALFWORD_DATA_ADDRESS - 4,
        4,
    );
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one ARM register-offset halfword store through the direct path"
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_halfword(ARM_HALFWORD_DATA_ADDRESS)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_load_multiple_writeback_no_program_counter_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_load_multiple_writeback_no_program_counter_block_test_machine(ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_load_multiple_writeback_no_program_counter_block_test_machine(ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(16, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(16, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the ARM load-multiple through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_arm_store_multiple_writeback_no_program_counter_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_arm_register_then_store_multiple_writeback_no_program_counter_block_test_machine(ARM_DATA_ADDRESS);
    let mut direct_machine = build_arm_register_then_store_multiple_writeback_no_program_counter_block_test_machine(ARM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(16, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(16, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the ARM store-multiple through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        ARM_DATA_ADDRESS + 8
    );
    assert_eq!(direct_machine.memory_map.read_word(ARM_DATA_ADDRESS).unwrap(), THUMB_STACK_FIRST_VALUE);
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(ARM_DATA_ADDRESS + 4)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_literal_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_literal_ewram_load_block_test_machine();
    let mut direct_machine = build_thumb_register_then_literal_ewram_load_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one literal load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_immediate_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_immediate_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 4);
    let mut direct_machine = build_thumb_register_then_immediate_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 4);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one immediate-offset load through the direct path"
    );
    assert_eq!(
        performance_counters.fallback_reason_count(GbaMachineArm7tdmiBlockFallbackReason::RegisterOnlyRunUnavailable),
        0,
        "expected the quiet direct-safe span probe to avoid the register-only miss fallback for the single load tail"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x2468_ACE0
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn contiguous_direct_safe_thumb_immediate_load_tail_records_executable_span() {
    let mut generic_machine = build_thumb_register_then_two_immediate_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 4);
    let mut direct_machine = build_thumb_register_then_two_immediate_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 4);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(16, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(16, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 2,
        "expected the direct-safe machine to execute at least two contiguous immediate-offset loads through the direct path"
    );
    assert!(
        performance_counters.direct_safe_memory_plan_instruction_count() >= 2,
        "expected performance counters to observe at least two direct-safe memory-plan instructions"
    );
    assert_eq!(
        performance_counters.fallback_reason_count(GbaMachineArm7tdmiBlockFallbackReason::RegisterOnlyRunUnavailable),
        0,
        "expected the quiet direct-safe span probe to avoid the register-only miss fallback for the contiguous load tail"
    );
    assert_eq!(
        performance_counters.fallback_reason_count(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanMissing),
        0,
        "expected the quiet direct-safe span probe to avoid recording failed eligibility probes as direct-safe fallback misses"
    );
    let direct_safe_span_candidate_count = performance_counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count();
    assert!(
        direct_safe_span_candidate_count <= 1,
        "expected at most one direct-safe executable-span candidate around the two contiguous loads"
    );
    if direct_safe_span_candidate_count != 0 {
        assert_eq!(
            performance_counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count(),
            2,
            "expected the observed direct-safe executable-span candidate to cover the two contiguous loads"
        );
        assert_eq!(
            performance_counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count(),
            2,
            "expected the largest observed direct-safe executable-span candidate to cover the two contiguous loads"
        );
    }
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x2468_ACE0
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn contiguous_direct_safe_thumb_immediate_store_tail_reproves_after_same_page_store_effect() {
    let mut generic_machine = build_thumb_register_then_two_immediate_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 4);
    let mut direct_machine = build_thumb_register_then_two_immediate_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 4);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(16, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(16, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 2,
        "expected the direct-safe machine to execute at least two contiguous immediate-offset stores through the direct path"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 2,
        "expected the executable span to re-prove and continue after a same-page store staled the prepared proof"
    );
    assert_eq!(direct_machine.memory_map.read_word(THUMB_DATA_ADDRESS).unwrap(), 0x55AA_1234);
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(THUMB_DATA_ADDRESS + 4)
            .unwrap(),
        0x55AA_1234
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn contiguous_direct_safe_thumb_store_tail_carries_block_transfer_plan() {
    let mut generic_machine = build_thumb_store_then_store_multiple_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    let mut direct_machine = build_thumb_store_then_store_multiple_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(16, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(16, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 2,
        "expected the direct-safe machine to execute the store and carried store-multiple through direct-safe plans"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 2,
        "expected the executable span to carry a preproved Thumb block-transfer plan past the preceding store"
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(THUMB_STACK_DATA_ADDRESS)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(THUMB_STACK_DATA_ADDRESS + 4)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        THUMB_STACK_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn contiguous_safe_io_thumb_store_tail_enters_executable_span() {
    let mut generic_machine = build_thumb_register_then_two_immediate_ime_store_block_test_machine();
    let mut direct_machine = build_thumb_register_then_two_immediate_ime_store_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(16, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(16, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 2,
        "expected the direct-safe machine to execute two safe-IO stores through the direct path"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 2,
        "expected adjacent span-eligible safe-IO stores to execute inside one direct-safe span"
    );
    assert_eq!(read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_immediate_rom_byte_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_rom_register_then_immediate_byte_load_block_test_machine();
    let mut direct_machine = build_thumb_rom_register_then_immediate_byte_load_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let direct_performance_counters = direct_machine.arm7tdmi_performance_counters();
    let prepared_direct_memory_execution_count =
        direct_performance_counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()];

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1 || prepared_direct_memory_execution_count >= 1,
        "expected the direct-safe machine to execute at least one ROM byte load through a direct memory path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        u32::from(THUMB_ROM_BYTE_DATA_VALUE)
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_register_offset_load_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 8, 8);
    let mut direct_machine = build_thumb_register_then_register_offset_ewram_load_block_test_machine(THUMB_DATA_ADDRESS - 8, 8);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one register-offset load through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xA5A5_2468
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_pop_no_program_counter_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_pop_no_program_counter_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    let mut direct_machine = build_thumb_register_then_pop_no_program_counter_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb POP without PC through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        THUMB_STACK_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_pop_no_program_counter_rejects_unaligned_stack_base() {
    let unaligned_stack_address = THUMB_STACK_DATA_ADDRESS + 1;
    let mut generic_machine = build_thumb_register_then_pop_no_program_counter_block_test_machine(unaligned_stack_address);
    let mut direct_machine = build_thumb_register_then_pop_no_program_counter_block_test_machine(unaligned_stack_address);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_direct_safe_thumb_block_transfer_unaligned_ewram_miss_recorded(&direct_machine);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_load_multiple_writeback_no_program_counter_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_load_multiple_writeback_no_program_counter_block_test_machine(THUMB_DATA_ADDRESS);
    let mut direct_machine = build_thumb_register_then_load_multiple_writeback_no_program_counter_block_test_machine(THUMB_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb load-multiple with writeback through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        THUMB_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_load_multiple_writeback_no_program_counter_accepts_rom_words() {
    let mut generic_machine = build_thumb_register_then_load_multiple_writeback_no_program_counter_rom_block_test_machine();
    let mut direct_machine = build_thumb_register_then_load_multiple_writeback_no_program_counter_rom_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);
    assert!(
        direct_machine
            .prove_direct_safe_load_region(THUMB_ROM_LITERAL_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap()
            .is_some()
    );
    assert!(
        direct_machine
            .prove_direct_safe_load_region(THUMB_ROM_LITERAL_DATA_ADDRESS + 4, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap()
            .is_some()
    );

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb ROM load-multiple through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        THUMB_ROM_LITERAL_DATA_ADDRESS + 8
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_load_multiple_writeback_no_program_counter_rejects_unaligned_base() {
    let unaligned_data_address = THUMB_DATA_ADDRESS + 1;
    let mut generic_machine = build_thumb_register_then_load_multiple_writeback_no_program_counter_block_test_machine(unaligned_data_address);
    let mut direct_machine = build_thumb_register_then_load_multiple_writeback_no_program_counter_block_test_machine(unaligned_data_address);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_direct_safe_thumb_block_transfer_unaligned_ewram_miss_recorded(&direct_machine);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_load_multiple_writeback_no_program_counter_rejects_base_in_register_list() {
    let mut generic_machine =
        build_thumb_register_then_load_multiple_block_test_machine_with_opcode_and_base_register(THUMB_LDMIA_R0_R0_R1_OPCODE, 0, THUMB_DATA_ADDRESS);
    let mut direct_machine =
        build_thumb_register_then_load_multiple_block_test_machine_with_opcode_and_base_register(THUMB_LDMIA_R0_R0_R1_OPCODE, 0, THUMB_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(direct_machine.runtime_safe_active_arm7tdmi_block_tail_op_count_for_test(), 0);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_push_no_link_register_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_push_no_link_register_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    let mut direct_machine = build_thumb_register_then_push_no_link_register_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    let pushed_stack_address = THUMB_STACK_DATA_ADDRESS - 8;
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb PUSH without LR through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        pushed_stack_address
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(pushed_stack_address)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(pushed_stack_address + 4)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_push_link_register_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_push_link_register_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    let mut direct_machine = build_thumb_register_then_push_link_register_block_test_machine(THUMB_STACK_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(12, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(12, &mut direct_step_outcome).unwrap();

    let pushed_stack_address = THUMB_STACK_DATA_ADDRESS - 12;
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb PUSH with LR through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        pushed_stack_address
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(pushed_stack_address)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(pushed_stack_address + 4)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(pushed_stack_address + 8)
            .unwrap(),
        THUMB_STACK_LINK_VALUE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_push_link_register_rejects_unaligned_stack_base() {
    let unaligned_stack_address = THUMB_STACK_DATA_ADDRESS + 1;
    let mut generic_machine = build_thumb_register_then_push_link_register_block_test_machine(unaligned_stack_address);
    let mut direct_machine = build_thumb_register_then_push_link_register_block_test_machine(unaligned_stack_address);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(12, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(12, &mut direct_step_outcome).unwrap();

    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_direct_safe_thumb_block_transfer_unaligned_ewram_miss_recorded(&direct_machine);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_store_multiple_no_program_counter_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_store_multiple_no_program_counter_block_test_machine(THUMB_DATA_ADDRESS);
    let mut direct_machine = build_thumb_register_then_store_multiple_no_program_counter_block_test_machine(THUMB_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb store-multiple without PC through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        THUMB_DATA_ADDRESS + 8
    );
    assert_eq!(direct_machine.memory_map.read_word(THUMB_DATA_ADDRESS).unwrap(), THUMB_STACK_FIRST_VALUE);
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(THUMB_DATA_ADDRESS + 4)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_store_multiple_no_program_counter_vram_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_store_multiple_no_program_counter_block_test_machine(THUMB_VRAM_DATA_ADDRESS);
    let mut direct_machine = build_thumb_register_then_store_multiple_no_program_counter_block_test_machine(THUMB_VRAM_DATA_ADDRESS);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the Thumb VRAM store-multiple without PC through the direct path"
    );
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        THUMB_VRAM_DATA_ADDRESS + 8
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(THUMB_VRAM_DATA_ADDRESS)
            .unwrap(),
        THUMB_STACK_FIRST_VALUE
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(THUMB_VRAM_DATA_ADDRESS + 4)
            .unwrap(),
        THUMB_STACK_SECOND_VALUE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_dma_setup_store_multiple_services_post_instruction_dma() {
    let mut generic_machine = build_thumb_register_then_dma_setup_store_multiple_block_test_machine(false, true);
    let mut direct_machine = build_thumb_register_then_dma_setup_store_multiple_block_test_machine(false, true);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the disabled DMA setup store-multiple through the direct path"
    );
    assert_eq!(
        generic_machine
            .memory_map
            .read_word(DMA_DESTINATION_DATA_ADDRESS)
            .unwrap(),
        DMA_SOURCE_DATA_VALUE
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(DMA_DESTINATION_DATA_ADDRESS)
            .unwrap(),
        DMA_SOURCE_DATA_VALUE
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_hblank_enabled_dma_setup_store_multiple_flushes_runtime_window_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_dma_setup_store_multiple_block_test_machine(true, false);
    let mut direct_machine = build_thumb_register_then_dma_setup_store_multiple_block_test_machine(true, false);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the delayed enabled DMA setup store-multiple through the direct path"
    );
    assert!(
        direct_machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
        "expected delayed enabled DMA setup stores to force a runtime flush after changing future DMA setup state"
    );
    assert_eq!(
        read_io_word_for_test(&generic_machine, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET),
        DMA_SOURCE_DATA_ADDRESS
    );
    assert_eq!(
        read_io_word_for_test(&direct_machine, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET),
        DMA_SOURCE_DATA_ADDRESS
    );
    assert_eq!(
        read_io_word_for_test(&generic_machine, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET),
        DMA_DESTINATION_DATA_ADDRESS
    );
    assert_eq!(
        read_io_word_for_test(&direct_machine, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET),
        DMA_DESTINATION_DATA_ADDRESS
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn standard_cached_thumb_dma_setup_word_store_uses_safe_io_before_direct_safe_memory_probe() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_STR_R1_R2_IMMEDIATE_0_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, DMA_DESTINATION_DATA_ADDRESS)?;
            register_file.write_register(2, DMA3DAD_LO_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine.set_execution_diagnostics_enabled(false);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(read_io_word_for_test(&machine, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET), DMA_DESTINATION_DATA_ADDRESS);
    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.direct_safe_memory_plan_instruction_count(), 1);
    assert_eq!(
        performance_counters.fallback_reason_count(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanMissing),
        0
    );
}

#[test]
fn direct_safe_thumb_store_multiple_no_program_counter_rejects_unaligned_base() {
    let unaligned_data_address = THUMB_DATA_ADDRESS + 1;
    let mut generic_machine = build_thumb_register_then_store_multiple_no_program_counter_block_test_machine(unaligned_data_address);
    let mut direct_machine = build_thumb_register_then_store_multiple_no_program_counter_block_test_machine(unaligned_data_address);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine.step_into(8, &mut generic_step_outcome).unwrap();
    direct_machine.step_into(8, &mut direct_step_outcome).unwrap();

    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_direct_safe_thumb_block_transfer_unaligned_ewram_miss_recorded(&direct_machine);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_immediate_byte_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDRB_R1_R2_IMMEDIATE_OPCODE, THUMB_DATA_ADDRESS - 7, 0x2468_ACE0),
        build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDRB_R1_R2_IMMEDIATE_OPCODE, THUMB_DATA_ADDRESS - 7, 0x2468_ACE0),
        0xE0,
        "expected the direct-safe machine to execute at least one immediate-offset byte load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE, THUMB_DATA_ADDRESS - 14, 0x2468_ACE0),
        build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE, THUMB_DATA_ADDRESS - 14, 0x2468_ACE0),
        0xACE0,
        "expected the direct-safe machine to execute at least one immediate-offset halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_save_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_save_load_block_test_machine(),
        build_thumb_register_then_immediate_save_load_block_test_machine(),
        0x5A5A,
        "expected the direct-safe machine to execute at least one save-window halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_eeprom_status_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_eeprom_status_load_block_test_machine(),
        build_thumb_register_then_immediate_eeprom_status_load_block_test_machine(),
        0,
        "expected the direct-safe machine to execute at least one EEPROM status halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_dispstat_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_dispstat_load_block_test_machine(),
        build_thumb_register_then_immediate_dispstat_load_block_test_machine(),
        u32::from(DISPSTAT_TEST_VALUE),
        "expected the direct-safe machine to execute at least one DISPSTAT halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_vcount_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_vcount_load_block_test_machine(),
        build_thumb_register_then_immediate_vcount_load_block_test_machine(),
        u32::from(VCOUNT_TEST_VALUE),
        "expected the direct-safe machine to execute at least one VCOUNT halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_waitcnt_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_waitcnt_load_block_test_machine(),
        build_thumb_register_then_immediate_waitcnt_load_block_test_machine(),
        u32::from(WAITCNT_TEST_VALUE),
        "expected the direct-safe machine to execute at least one WAITCNT halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_ime_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ime_load_block_test_machine(),
        build_thumb_register_then_immediate_ime_load_block_test_machine(),
        u32::from(IME_TEST_VALUE),
        "expected the direct-safe machine to execute at least one IME halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_ie_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ie_load_block_test_machine(),
        build_thumb_register_then_immediate_ie_load_block_test_machine(),
        u32::from(IE_TEST_VALUE),
        "expected the direct-safe machine to execute at least one IE halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_keyinput_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_keyinput_load_block_test_machine(),
        build_thumb_register_then_immediate_keyinput_load_block_test_machine(),
        u32::from(KEYINPUT_TEST_VALUE),
        "expected the direct-safe machine to execute at least one KEYINPUT halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_dma_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_dma_load_block_test_machine(),
        build_thumb_register_then_immediate_dma_load_block_test_machine(),
        u32::from(DMA3DAD_LO_TEST_VALUE),
        "expected the direct-safe machine to execute at least one DMA halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_dma_word_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_dma_word_load_block_test_machine(),
        build_thumb_register_then_immediate_dma_word_load_block_test_machine(),
        0xCAFE_BEEF,
        "expected the direct-safe machine to execute at least one DMA word load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_register_offset_byte_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 9,
            9,
            0xA5A5_2468,
        ),
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 9,
            9,
            0xA5A5_2468,
        ),
        0x68,
        "expected the direct-safe machine to execute at least one register-offset byte load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_register_offset_signed_byte_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRSB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 9,
            11,
            0xA5A5_2468,
        ),
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRSB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 9,
            11,
            0xA5A5_2468,
        ),
        0xFFFF_FFA5,
        "expected the direct-safe machine to execute at least one register-offset signed byte load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_register_offset_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 10,
            10,
            0xA5A5_2468,
        ),
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 10,
            10,
            0xA5A5_2468,
        ),
        0x2468,
        "expected the direct-safe machine to execute at least one register-offset halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_register_offset_signed_halfword_load_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRSH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 10,
            12,
            0xA5A5_2468,
        ),
        build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
            THUMB_LDRSH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 10,
            12,
            0xA5A5_2468,
        ),
        0xFFFF_A5A5,
        "expected the direct-safe machine to execute at least one register-offset signed halfword load through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_store_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_immediate_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 4);
    let mut direct_machine = build_thumb_register_then_immediate_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 4);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one immediate-offset store through the direct path"
    );
    assert_eq!(direct_machine.memory_map.read_word(THUMB_DATA_ADDRESS).unwrap(), 0x55AA_1234);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_register_offset_store_tail_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_register_offset_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 8, 8);
    let mut direct_machine = build_thumb_register_then_register_offset_ewram_store_block_test_machine(THUMB_DATA_ADDRESS - 8, 8);
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute at least one register-offset store through the direct path"
    );
    assert_eq!(direct_machine.memory_map.read_word(THUMB_DATA_ADDRESS).unwrap(), 0xAA55_5678);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_immediate_byte_store_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_store_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
            THUMB_STRB_R1_R2_IMMEDIATE_OPCODE,
            THUMB_DATA_ADDRESS - 7,
            0x55AA_1234,
            0xCAFE_BABE,
        ),
        build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
            THUMB_STRB_R1_R2_IMMEDIATE_OPCODE,
            THUMB_DATA_ADDRESS - 7,
            0x55AA_1234,
            0xCAFE_BABE,
        ),
        0xCAFE_BA34,
        "expected the direct-safe machine to execute at least one immediate-offset byte store through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_halfword_store_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_store_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
            THUMB_STRH_R1_R2_IMMEDIATE_OPCODE,
            THUMB_DATA_ADDRESS - 14,
            0x55AA_1234,
            0xCAFE_BABE,
        ),
        build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
            THUMB_STRH_R1_R2_IMMEDIATE_OPCODE,
            THUMB_DATA_ADDRESS - 14,
            0x55AA_1234,
            0xCAFE_BABE,
        ),
        0xCAFE_1234,
        "expected the direct-safe machine to execute at least one immediate-offset halfword store through the direct path",
    );
}

#[test]
fn direct_safe_thumb_immediate_ime_halfword_store_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_interrupt_control_store_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ime_store_block_test_machine(0x0001, 0x0001, 0x0000),
        build_thumb_register_then_immediate_ime_store_block_test_machine(0x0001, 0x0001, 0x0000),
        true,
    );
}

#[test]
fn direct_safe_thumb_immediate_ime_halfword_store_that_enables_pending_irq_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_interrupt_control_store_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_immediate_ime_store_block_test_machine(0x0001, 0x0001, 0x0001),
        build_thumb_register_then_immediate_ime_store_block_test_machine(0x0001, 0x0001, 0x0001),
        true,
    );
}

#[test]
fn direct_safe_thumb_immediate_dispstat_halfword_store_flushes_runtime_window_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_immediate_dispstat_store_block_test_machine(0x0038);
    let mut direct_machine = build_thumb_register_then_immediate_dispstat_store_block_test_machine(0x0038);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the DISPSTAT store through the safe IO active-tail path"
    );
    assert!(
        direct_machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
        "expected the DISPSTAT store path to force a runtime flush after the PPU MMIO side effect"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 1,
        "expected the runtime-flushing DISPSTAT store to enter the direct-safe span path before stopping for the flush"
    );
    assert_eq!(
        read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_DISPSTAT_OFFSET),
        read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_DISPSTAT_OFFSET)
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_immediate_waitcnt_halfword_store_flushes_runtime_window_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_immediate_waitcnt_store_block_test_machine(0x0414);
    let mut direct_machine = build_thumb_register_then_immediate_waitcnt_store_block_test_machine(0x0414);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the WAITCNT store through the safe IO active-tail path"
    );
    assert!(
        direct_machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
        "expected the WAITCNT store path to force a runtime flush after the timing side effect"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 1,
        "expected the runtime-flushing WAITCNT store to enter the direct-safe span path before stopping for the flush"
    );
    assert_eq!(
        read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_ppu_store_multiple_flushes_runtime_window_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_ppu_store_multiple_block_test_machine();
    let mut direct_machine = build_thumb_register_then_ppu_store_multiple_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the PPU STMIA through the safe IO active-tail path"
    );
    assert!(
        direct_machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
        "expected the PPU STMIA path to force a runtime flush after the MMIO side effects"
    );
    assert_eq!(
        read_io_word_for_test(&generic_machine, GBA_IO_REGISTER_DISPSTAT_OFFSET),
        read_io_word_for_test(&direct_machine, GBA_IO_REGISTER_DISPSTAT_OFFSET)
    );
    assert_eq!(
        read_io_word_for_test(&generic_machine, GBA_IO_REGISTER_BG0CNT_OFFSET),
        read_io_word_for_test(&direct_machine, GBA_IO_REGISTER_BG0CNT_OFFSET)
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_immediate_dma_word_store_services_post_instruction_dma() {
    let mut generic_machine = build_thumb_register_then_immediate_dma_word_store_block_test_machine();
    let mut direct_machine = build_thumb_register_then_immediate_dma_word_store_block_test_machine();
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();
    let performance_counters = direct_machine.arm7tdmi_performance_counters();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the DMA count/control word store through the active-tail direct path"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count() >= 1,
        "expected the DMA count/control word store to enter the executable span path before stopping for post-instruction DMA service"
    );
    assert!(
        performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts()
            [GbaMachineArm7tdmiDirectSafeSpanRunStopReason::PostInstructionDma.index()]
            >= 1,
        "expected the executable span run to stop immediately after the DMA-arming store"
    );
    assert_eq!(generic_machine.dma_controller.pending_channel(), None);
    assert_eq!(direct_machine.dma_controller.pending_channel(), None);
    assert_eq!(
        generic_machine
            .memory_map
            .read_word(DMA_DESTINATION_DATA_ADDRESS)
            .unwrap(),
        DMA_SOURCE_DATA_VALUE
    );
    assert_eq!(
        direct_machine
            .memory_map
            .read_word(DMA_DESTINATION_DATA_ADDRESS)
            .unwrap(),
        DMA_SOURCE_DATA_VALUE
    );
    assert_eq!(
        generic_step_outcome.serviced_dma_transfer_count(),
        direct_step_outcome.serviced_dma_transfer_count()
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_hblank_dma_halfword_control_store_flushes_runtime_window_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_immediate_dma_halfword_control_store_block_test_machine(DMA_HBLANK_CONTROL_VALUE);
    let mut direct_machine = build_thumb_register_then_immediate_dma_halfword_control_store_block_test_machine(DMA_HBLANK_CONTROL_VALUE);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the delayed DMA control halfword store through the active-tail path"
    );
    assert!(
        direct_machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
        "expected delayed DMA control stores to force a runtime flush after latching future timing work"
    );
    assert_eq!(generic_machine.dma_controller.pending_channel(), None);
    assert_eq!(direct_machine.dma_controller.pending_channel(), None);
    assert_eq!(
        read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET),
        read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET)
    );
    assert_eq!(
        generic_step_outcome.serviced_dma_transfer_count(),
        direct_step_outcome.serviced_dma_transfer_count()
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_hblank_dma_count_control_word_store_flushes_runtime_window_and_matches_generic_entry_runtime_state() {
    let mut generic_machine = build_thumb_register_then_immediate_dma_word_store_block_test_machine_with_value(DMA_HBLANK_WORD_STORE_VALUE);
    let mut direct_machine = build_thumb_register_then_immediate_dma_word_store_block_test_machine_with_value(DMA_HBLANK_WORD_STORE_VALUE);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(
        direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
        "expected the direct-safe machine to execute the delayed DMA count/control word store through the active-tail path"
    );
    assert!(
        direct_machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
        "expected delayed DMA count/control word stores to force a runtime flush after latching future timing work"
    );
    assert_eq!(generic_machine.dma_controller.pending_channel(), None);
    assert_eq!(direct_machine.dma_controller.pending_channel(), None);
    assert_eq!(
        read_io_word_for_test(&generic_machine, GBA_IO_REGISTER_DMA3CNT_LO_OFFSET),
        read_io_word_for_test(&direct_machine, GBA_IO_REGISTER_DMA3CNT_LO_OFFSET)
    );
    assert_eq!(
        generic_step_outcome.serviced_dma_transfer_count(),
        direct_step_outcome.serviced_dma_transfer_count()
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

#[test]
fn direct_safe_thumb_immediate_disabled_dma_source_word_store_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_dma_setup_word_store_tail_matches_generic_entry_runtime_state(false, true);
}

#[test]
fn direct_safe_thumb_hblank_enabled_dma_source_word_store_flushes_runtime_window_and_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_dma_setup_word_store_tail_matches_generic_entry_runtime_state(true, true);
}

#[test]
fn direct_safe_thumb_register_offset_byte_store_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_store_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
            THUMB_STRB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 9,
            9,
            0xAA55_5678,
            0xCAFE_BABE,
        ),
        build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
            THUMB_STRB_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 9,
            9,
            0xAA55_5678,
            0xCAFE_BABE,
        ),
        0xCAFE_BA78,
        "expected the direct-safe machine to execute at least one register-offset byte store through the direct path",
    );
}

#[test]
fn direct_safe_thumb_register_offset_halfword_store_tail_matches_generic_entry_runtime_state() {
    assert_direct_safe_thumb_store_tail_matches_generic_entry_runtime_state(
        build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
            THUMB_STRH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 10,
            10,
            0xAA55_5678,
            0xCAFE_BABE,
        ),
        build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
            THUMB_STRH_R1_R2_R3_REGISTER_OFFSET_OPCODE,
            THUMB_DATA_ADDRESS - 10,
            10,
            0xAA55_5678,
            0xCAFE_BABE,
        ),
        0xCAFE_5678,
        "expected the direct-safe machine to execute at least one register-offset halfword store through the direct path",
    );
}

#[test]
fn arm_multiply_starts_a_cached_block_and_reuses_it_after_looping_back() {
    let mut machine = build_arm_multiply_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_MUL_R1_R2_R3_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 8);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), ARM_ADD_R2_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), ARM_BRANCH_TO_BLOCK_START_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), ARM_MUL_R1_R2_R3_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn thumb_high_register_operations_start_a_cached_block_and_reuse_it_after_looping_back() {
    let mut machine = build_thumb_register_operation_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), u32::from(THUMB_HIGH_REGISTER_NOP_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), THUMB_SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), u32::from(THUMB_HIGH_REGISTER_NOP_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THUMB_THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), u32::from(THUMB_HIGH_REGISTER_NOP_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), THUMB_BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), u32::from(THUMB_BRANCH_TO_BLOCK_START_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), u32::from(THUMB_HIGH_REGISTER_NOP_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn arm_program_status_reads_start_a_cached_block_and_reuse_it_after_looping_back() {
    let mut machine = build_arm_program_status_read_block_test_machine();
    let expected_program_status_register_bits = machine
        .arm7tdmi_register_file()
        .program_status_register()
        .bits();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_MRS_R1_CPSR_OPCODE);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        expected_program_status_register_bits
    );
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R0_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), ARM_ADD_R2_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), ARM_BRANCH_TO_BLOCK_START_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), ARM_MRS_R1_CPSR_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn arm_program_status_flag_writes_start_a_cached_block_and_reuse_it_after_looping_back() {
    let mut machine = build_arm_program_status_flag_write_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_MSR_CPSR_FLAGS_IMMEDIATE_OPCODE);
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R0_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), ARM_ADD_R2_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), ARM_BRANCH_TO_BLOCK_START_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), ARM_MSR_CPSR_FLAGS_IMMEDIATE_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn arm_word_loads_start_a_cached_block_and_reuse_it_after_looping_back() {
    let mut machine = build_arm_word_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_LDR_R1_FROM_R0_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1357_9BDF);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1357_9BE0);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), ARM_ADD_R2_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), ARM_BRANCH_TO_BLOCK_START_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), ARM_LDR_R1_FROM_R0_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn arm_signed_halfword_loads_start_a_cached_block_and_reuse_it_after_looping_back() {
    let mut machine = build_arm_signed_halfword_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), ARM_LDRSH_R1_FROM_R0_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xFFFF_FF80);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), ARM_ADD_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xFFFF_FF81);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), ARM_ADD_R2_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), ARM_BRANCH_TO_BLOCK_START_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), ARM_LDRSH_R1_FROM_R0_OPCODE);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

#[test]
fn thumb_word_loads_start_a_cached_block_and_reuse_it_after_looping_back() {
    let mut machine = build_thumb_word_load_block_test_machine();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(first_instruction_step.opcode_bits(), u32::from(THUMB_LDR_R1_R2_IMMEDIATE_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2468_ACE0);
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), THUMB_SECOND_INSTRUCTION_ADDRESS);
    assert_eq!(second_instruction_step.opcode_bits(), u32::from(THUMB_HIGH_REGISTER_NOP_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());

    let third_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(third_instruction_step.instruction_address(), THUMB_THIRD_INSTRUCTION_ADDRESS);
    assert_eq!(third_instruction_step.opcode_bits(), u32::from(THUMB_HIGH_REGISTER_NOP_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_instruction_step.instruction_address(), THUMB_BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), u32::from(THUMB_BRANCH_TO_BLOCK_START_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(!machine.arm7tdmi_has_active_block_cursor());

    let looped_first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(looped_first_instruction_step.instruction_address(), THUMB_FIRST_INSTRUCTION_ADDRESS);
    assert_eq!(looped_first_instruction_step.opcode_bits(), u32::from(THUMB_LDR_R1_R2_IMMEDIATE_OPCODE));
    assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    assert!(machine.arm7tdmi_has_active_block_cursor());
}

fn assert_runtime_visible_machine_state_matches(
    expected_machine: &GbaMachine,
    actual_machine: &GbaMachine,
) {
    for register_index in 0..ARM_GENERAL_REGISTER_COUNT {
        assert_eq!(
            actual_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            expected_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "general register r{register_index} differed"
        );
    }

    assert_eq!(
        actual_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        expected_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits()
    );
    assert_eq!(
        actual_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|program_status_register| program_status_register.bits()),
        expected_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|program_status_register| program_status_register.bits())
    );
    assert_eq!(actual_machine.arm7tdmi_cycle_overrun, expected_machine.arm7tdmi_cycle_overrun);
    assert_eq!(
        actual_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        expected_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        actual_machine.active_game_pak_irq_entry_delay_cycles,
        expected_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        actual_machine.pending_game_pak_irq_entry_delay_cycles,
        expected_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        actual_machine.pending_no_bios_intr_wait_interrupt_mask,
        expected_machine.pending_no_bios_intr_wait_interrupt_mask
    );
    assert_eq!(
        actual_machine.pending_no_bios_intr_wait_return_state,
        expected_machine.pending_no_bios_intr_wait_return_state
    );
    assert_eq!(
        actual_machine.arm7tdmi_game_pak_prefetch_state,
        expected_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(actual_machine.arm7tdmi_sequential_fetch_queue, expected_machine.arm7tdmi_sequential_fetch_queue);
    assert_eq!(
        actual_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        expected_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
    assert_eq!(actual_machine.arm7tdmi_active_block_cursor, expected_machine.arm7tdmi_active_block_cursor);
    assert_eq!(actual_machine.arm7tdmi_low_power_state, expected_machine.arm7tdmi_low_power_state);
    assert_eq!(actual_machine.no_bios_irq_handler_active, expected_machine.no_bios_irq_handler_active);
}

fn assert_runtime_safe_tail_contains_direct_safe_candidate(machine: &GbaMachine) {
    assert!(
        machine.runtime_safe_active_arm7tdmi_block_tail_op_count_for_test() >= 1,
        "expected the active runtime-safe tail to contain a direct-safe memory-plan candidate"
    );
}

fn assert_direct_safe_thumb_block_transfer_unaligned_ewram_miss_recorded(machine: &GbaMachine) {
    let performance_counters = machine.arm7tdmi_performance_counters();
    assert!(
        performance_counters.direct_safe_memory_plan_missing_reason_counts()[GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnalignedAddress.index()] >= 1,
        "expected a direct-safe Thumb block-transfer miss to record an unaligned-address reason"
    );
    assert!(
        performance_counters.direct_safe_memory_plan_missing_address_region_counts()[2] >= 1,
        "expected a direct-safe Thumb block-transfer miss to record the EWRAM address region"
    );
}

fn assert_direct_safe_thumb_load_tail_matches_generic_entry_runtime_state(
    mut generic_machine: GbaMachine,
    mut direct_machine: GbaMachine,
    expected_loaded_value: u32,
    direct_path_message: &str,
) {
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1, "{direct_path_message}");
    assert_eq!(
        direct_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        expected_loaded_value
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

fn assert_direct_safe_thumb_store_tail_matches_generic_entry_runtime_state(
    mut generic_machine: GbaMachine,
    mut direct_machine: GbaMachine,
    expected_data_word: u32,
    direct_path_message: &str,
) {
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1, "{direct_path_message}");
    assert_eq!(
        generic_machine
            .memory_map
            .read_word(THUMB_DATA_ADDRESS)
            .unwrap(),
        expected_data_word
    );
    assert_eq!(direct_machine.memory_map.read_word(THUMB_DATA_ADDRESS).unwrap(), expected_data_word);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

fn assert_direct_safe_thumb_interrupt_control_store_tail_matches_generic_entry_runtime_state(
    mut generic_machine: GbaMachine,
    mut direct_machine: GbaMachine,
    expected_direct_safe_execution: bool,
) {
    direct_machine.set_execution_diagnostics_enabled(false);

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    if expected_direct_safe_execution {
        assert!(
            direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
            "expected the direct-safe machine to execute the safe IME store through the direct path"
        );
    } else {
        assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    }
    assert_eq!(read_io_halfword_for_test(&generic_machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(read_io_halfword_for_test(&direct_machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

fn read_io_halfword_for_test(
    machine: &GbaMachine,
    register_offset: u16,
) -> u16 {
    machine
        .memory_map
        .io_register_bank()
        .unwrap()
        .read_halfword(u32::from(register_offset))
        .unwrap()
}

fn read_io_word_for_test(
    machine: &GbaMachine,
    register_offset: u16,
) -> u32 {
    let low = u32::from(read_io_halfword_for_test(machine, register_offset));
    let high = u32::from(read_io_halfword_for_test(machine, register_offset + 2));
    low | (high << 16)
}

fn assert_direct_safe_thumb_dma_setup_word_store_tail_matches_generic_entry_runtime_state(
    channel_enabled: bool,
    expected_direct_safe_execution: bool,
) {
    let mut generic_machine = build_thumb_register_then_immediate_dma_setup_word_store_block_test_machine(channel_enabled);
    let mut direct_machine = build_thumb_register_then_immediate_dma_setup_word_store_block_test_machine(channel_enabled);
    direct_machine.set_execution_diagnostics_enabled(false);
    direct_machine.set_arm7tdmi_performance_counters_enabled(true);
    direct_machine.reset_arm7tdmi_performance_counters();

    let generic_first_instruction_step = generic_machine.execute_next_arm7tdmi_instruction().unwrap();
    let direct_first_instruction_step = direct_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(generic_first_instruction_step, direct_first_instruction_step);
    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_runtime_safe_tail_contains_direct_safe_candidate(&direct_machine);

    let mut generic_step_outcome = GbaMachineStepOutcome::default();
    let mut direct_step_outcome = GbaMachineStepOutcome::default();
    generic_machine
        .step_into(64, &mut generic_step_outcome)
        .unwrap();
    direct_machine.step_into(64, &mut direct_step_outcome).unwrap();

    assert_eq!(generic_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    if expected_direct_safe_execution {
        assert!(
            direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count() >= 1,
            "expected the direct-safe machine to execute the DMA source setup word store through the direct path"
        );
        if channel_enabled {
            assert!(
                direct_machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count() >= 1,
                "expected delayed enabled DMA setup stores to force a runtime flush after changing future DMA setup state"
            );
        }
    } else {
        assert_eq!(direct_machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    }
    assert_eq!(
        read_io_word_for_test(&generic_machine, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET),
        DMA_SOURCE_DATA_ADDRESS
    );
    assert_eq!(
        read_io_word_for_test(&direct_machine, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET),
        DMA_SOURCE_DATA_ADDRESS
    );
    assert_eq!(
        generic_step_outcome.executed_arm7tdmi_instruction_count(),
        direct_step_outcome.executed_arm7tdmi_instruction_count()
    );
    assert_runtime_visible_machine_state_matches(&generic_machine, &direct_machine);
}

fn build_arm_work_ram_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R0_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R1_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_condition_failed_branch_entry_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_EQ_BRANCH_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_condition_failed_memory_entry_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_EQ_LDR_R1_FROM_R0_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R1_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, ARM_DATA_ADDRESS)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_taken_branch_entry_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_SECOND_INSTRUCTION_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_taken_branch_entry_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_THIRD_INSTRUCTION_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_MOV_R0_ONE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_MOV_R2_TWO_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_control_transfer_entry_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_MOV_PC_R8_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_MOV_R0_ONE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_MOV_R2_TWO_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(8, THUMB_THIRD_INSTRUCTION_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_multiply_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_MUL_R1_R2_R3_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R1_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 7)?;
            register_file.write_register(3, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_operation_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(8, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_data_processing_tail_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_MOV_R0_ONE_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_ADD_R0_TWO_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_CMP_R0_THREE_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_literal_ewram_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDR_R1_LITERAL_EWRAM_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_LITERAL_EWRAM_DATA_ADDRESS, 0xCAFE_BABE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(8, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_pop_no_program_counter_block_test_machine(stack_pointer_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_POP_R0_R1_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    let aligned_stack_pointer_value = Arm7tdmiMemoryAccessWidth::Word.aligned_address(stack_pointer_value);
    write_word(&mut machine, aligned_stack_pointer_value, THUMB_STACK_FIRST_VALUE);
    write_word(
        &mut machine,
        aligned_stack_pointer_value.wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count()),
        THUMB_STACK_SECOND_VALUE,
    );
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, stack_pointer_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_push_link_register_block_test_machine(stack_pointer_value: u32) -> GbaMachine {
    build_thumb_register_then_push_block_test_machine_with_opcode(stack_pointer_value, THUMB_PUSH_R0_R1_LR_OPCODE)
}

fn build_thumb_register_then_push_no_link_register_block_test_machine(stack_pointer_value: u32) -> GbaMachine {
    build_thumb_register_then_push_block_test_machine_with_opcode(stack_pointer_value, THUMB_PUSH_R0_R1_OPCODE)
}

fn build_thumb_register_then_push_block_test_machine_with_opcode(
    stack_pointer_value: u32,
    opcode: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, opcode);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, THUMB_STACK_FIRST_VALUE)?;
            register_file.write_register(1, THUMB_STACK_SECOND_VALUE)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, THUMB_STACK_LINK_VALUE)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, stack_pointer_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_load_multiple_writeback_no_program_counter_block_test_machine(base_register_value: u32) -> GbaMachine {
    build_thumb_register_then_load_multiple_block_test_machine_with_opcode_and_base_register(THUMB_LDMIA_R2_R0_R1_OPCODE, 2, base_register_value)
}

fn build_thumb_load_multiple_entry_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_LDMIA_R2_R0_R1_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    let aligned_base_register_value = Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_register_value);
    write_word(&mut machine, aligned_base_register_value, THUMB_STACK_FIRST_VALUE);
    write_word(
        &mut machine,
        aligned_base_register_value.wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count()),
        THUMB_STACK_SECOND_VALUE,
    );
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_load_multiple_writeback_no_program_counter_rom_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0000_0800);
    rom_bytes[(THUMB_ROM_LITERAL_DATA_ADDRESS - 0x0800_0000) as usize..(THUMB_ROM_LITERAL_DATA_ADDRESS - 0x0800_0000) as usize + 4]
        .copy_from_slice(&THUMB_STACK_FIRST_VALUE.to_le_bytes());
    rom_bytes[(THUMB_ROM_LITERAL_DATA_ADDRESS - 0x0800_0000) as usize + 4..(THUMB_ROM_LITERAL_DATA_ADDRESS - 0x0800_0000) as usize + 8]
        .copy_from_slice(&THUMB_STACK_SECOND_VALUE.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDMIA_R2_R0_R1_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, THUMB_ROM_LITERAL_DATA_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_load_multiple_block_test_machine_with_opcode_and_base_register(
    opcode: u16,
    base_register_index: usize,
    base_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, opcode);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    let aligned_base_register_value = Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_register_value);
    write_word(&mut machine, aligned_base_register_value, THUMB_STACK_FIRST_VALUE);
    write_word(
        &mut machine,
        aligned_base_register_value.wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count()),
        THUMB_STACK_SECOND_VALUE,
    );
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(base_register_index, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_store_multiple_no_program_counter_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STMIA_R2_R0_R1_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, THUMB_STACK_FIRST_VALUE)?;
            register_file.write_register(1, THUMB_STACK_SECOND_VALUE)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_dma_setup_store_multiple_block_test_machine(
    channel_enabled: bool,
    include_control_write: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(
        &mut machine,
        THUMB_SECOND_INSTRUCTION_ADDRESS,
        if include_control_write {
            THUMB_STMIA_R2_R0_R1_R3_OPCODE
        } else {
            THUMB_STMIA_R2_R0_R1_OPCODE
        },
    );
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, DMA_SOURCE_DATA_ADDRESS, DMA_SOURCE_DATA_VALUE);
    if channel_enabled {
        machine
            .memory_map
            .io_register_bank_mut()
            .unwrap()
            .write_halfword(u32::from(GBA_IO_REGISTER_DMA3CNT_HI_OFFSET), DMA_HBLANK_CONTROL_VALUE)
            .unwrap();
    }
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, DMA_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(1, DMA_DESTINATION_DATA_ADDRESS)?;
            register_file.write_register(2, DMA3SAD_LO_ADDRESS)?;
            register_file.write_register(3, DMA_IMMEDIATE_WORD_STORE_VALUE)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_ppu_store_multiple_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STMIA_R2_R0_R1_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, PPU_BLOCK_FIRST_WORD_VALUE)?;
            register_file.write_register(1, PPU_BLOCK_SECOND_WORD_VALUE)?;
            register_file.write_register(2, DISPSTAT_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_store_then_store_multiple_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_STMIA_R2_R0_R1_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, base_register_value, 0);
    write_word(&mut machine, base_register_value + 4, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, THUMB_STACK_FIRST_VALUE)?;
            register_file.write_register(1, THUMB_STACK_SECOND_VALUE)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_ewram_load_block_test_machine(base_register_value: u32) -> GbaMachine {
    build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(THUMB_LDR_R1_R2_IMMEDIATE_OPCODE, base_register_value, 0x2468_ACE0)
}

fn build_thumb_register_then_two_immediate_ewram_load_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_LDR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_DATA_ADDRESS, 0x2468_ACE0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_two_immediate_ewram_store_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_STR_R1_R2_IMMEDIATE_8_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_DATA_ADDRESS, 0);
    write_word(&mut machine, THUMB_DATA_ADDRESS + 4, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0x55AA_1234)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_ewram_load_block_test_machine_with_opcode(
    load_opcode: u16,
    base_register_value: u32,
    data_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, load_opcode);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_DATA_ADDRESS, data_value);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_save_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine
        .memory_map
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Sram))
        .unwrap();
    machine
        .memory_map
        .store(THUMB_SAVE_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, u32::from(THUMB_SAVE_DATA_VALUE))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, THUMB_SAVE_DATA_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_eeprom_status_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine
        .memory_map
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Eeprom))
        .unwrap();
    machine
        .memory_map
        .force_cartridge_eeprom_settle_remaining_cycles_for_testing(100_000)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, THUMB_EEPROM_STATUS_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_dispstat_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DISPSTAT_OFFSET, DISPSTAT_TEST_VALUE);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, DISPSTAT_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_vcount_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_VCOUNT_OFFSET, VCOUNT_TEST_VALUE);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, VCOUNT_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_vcount_byte_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRB_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_VCOUNT_OFFSET, VCOUNT_TEST_VALUE);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, VCOUNT_ADDRESS - 7)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_waitcnt_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_halfword(&mut machine, WAITCNT_ADDRESS, WAITCNT_TEST_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, WAITCNT_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_ime_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_halfword(&mut machine, IME_ADDRESS, IME_TEST_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, IME_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_ie_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_halfword(&mut machine, IE_ADDRESS, IE_TEST_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, IE_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_keyinput_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.set_key_input_register_value(KEYINPUT_TEST_VALUE);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, KEYINPUT_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_dma_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, DMA3DAD_LO_TEST_VALUE);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, DMA3DAD_LO_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_dma_word_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_LDR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, DMA3DAD_LO_TEST_VALUE);
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA3DAD_HI_OFFSET, DMA3DAD_HI_TEST_VALUE);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, DMA3DAD_LO_ADDRESS - 4)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_register_offset_ewram_load_block_test_machine(
    base_register_value: u32,
    offset_register_value: u32,
) -> GbaMachine {
    build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
        THUMB_LDR_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        base_register_value,
        offset_register_value,
        0xA5A5_2468,
    )
}

fn build_thumb_register_then_register_offset_ewram_load_block_test_machine_with_opcode(
    load_opcode: u16,
    base_register_value: u32,
    offset_register_value: u32,
    data_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, load_opcode);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_DATA_ADDRESS, data_value);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(3, offset_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_ewram_store_block_test_machine(base_register_value: u32) -> GbaMachine {
    build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(THUMB_STR_R1_R2_IMMEDIATE_OPCODE, base_register_value, 0x55AA_1234, 0)
}

fn build_thumb_register_then_immediate_ewram_store_block_test_machine_with_opcode(
    store_opcode: u16,
    base_register_value: u32,
    stored_value: u32,
    initial_data_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, store_opcode);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_DATA_ADDRESS, initial_data_value);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, stored_value)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_ime_store_block_test_machine(
    stored_value: u16,
    interrupt_enable: u16,
    interrupt_request: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), interrupt_enable)?;
            register_bank.request_interrupts(interrupt_request);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0)
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, u32::from(stored_value))?;
            register_file.write_register(2, IME_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_two_immediate_ime_store_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_STRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, u32::from(IME_TEST_VALUE))?;
            register_file.write_register(2, IME_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_dispstat_store_block_test_machine(stored_value: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, u32::from(stored_value))?;
            register_file.write_register(2, DISPSTAT_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_waitcnt_store_block_test_machine(stored_value: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, u32::from(stored_value))?;
            register_file.write_register(2, WAITCNT_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_dma_word_store_block_test_machine() -> GbaMachine {
    build_thumb_register_then_immediate_dma_word_store_block_test_machine_with_value(DMA_IMMEDIATE_WORD_STORE_VALUE)
}

fn build_thumb_register_then_immediate_dma_word_store_block_test_machine_with_value(stored_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, DMA_SOURCE_DATA_ADDRESS, DMA_SOURCE_DATA_VALUE);
    {
        let dma_controller = &mut machine.dma_controller;
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                dma_controller.write_source_address(register_bank, GbaDmaChannelId::Dma3, DMA_SOURCE_DATA_ADDRESS)?;
                dma_controller.write_destination_address(register_bank, GbaDmaChannelId::Dma3, DMA_DESTINATION_DATA_ADDRESS)?;
                Ok(())
            })
            .unwrap();
    }
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, stored_value)?;
            register_file.write_register(2, DMA3CNT_LO_ADDRESS - 4)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_dma_halfword_control_store_block_test_machine(stored_value: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STRH_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, u32::from(stored_value))?;
            register_file.write_register(2, DMA3CNT_HI_ADDRESS - 14)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_immediate_dma_setup_word_store_block_test_machine(channel_enabled: bool) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    if channel_enabled {
        let dma_controller = &mut machine.dma_controller;
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| dma_controller.write_control(register_bank, GbaDmaChannelId::Dma3, DMA_HBLANK_CONTROL_VALUE))
            .unwrap();
    }
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, DMA_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, DMA3SAD_LO_ADDRESS - 4)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_register_offset_ewram_store_block_test_machine(
    base_register_value: u32,
    offset_register_value: u32,
) -> GbaMachine {
    build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
        THUMB_STR_R1_R2_R3_REGISTER_OFFSET_OPCODE,
        base_register_value,
        offset_register_value,
        0xAA55_5678,
        0,
    )
}

fn build_thumb_register_then_register_offset_ewram_store_block_test_machine_with_opcode(
    store_opcode: u16,
    base_register_value: u32,
    offset_register_value: u32,
    stored_value: u32,
    initial_data_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, store_opcode);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_DATA_ADDRESS, initial_data_value);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, stored_value)?;
            register_file.write_register(2, base_register_value)?;
            register_file.write_register(3, offset_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_iwram_register_then_literal_io_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_IWRAM_IO_PROOF_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(
        &mut machine,
        THUMB_IWRAM_IO_PROOF_SECOND_INSTRUCTION_ADDRESS,
        THUMB_LDR_R1_LITERAL_MAX_OFFSET_OPCODE,
    );
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(8, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_IWRAM_IO_PROOF_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_rom_register_then_literal_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0000_0800);
    rom_bytes[0x0000..0x0002].copy_from_slice(&THUMB_HIGH_REGISTER_NOP_OPCODE.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&THUMB_LDR_R1_LITERAL_MAX_OFFSET_OPCODE.to_le_bytes());
    rom_bytes[0x0400..0x0404].copy_from_slice(&0xCAFE_BABEu32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(8, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_ROM_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_rom_register_then_immediate_byte_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0000_0800);
    rom_bytes[0x0000..0x0002].copy_from_slice(&THUMB_HIGH_REGISTER_NOP_OPCODE.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&THUMB_LDRB_R1_R2_IMMEDIATE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0006].copy_from_slice(&THUMB_BRANCH_TO_BLOCK_START_OPCODE.to_le_bytes());
    rom_bytes[(THUMB_ROM_BYTE_DATA_ADDRESS - 0x0800_0000) as usize] = THUMB_ROM_BYTE_DATA_VALUE;
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(2, THUMB_ROM_BYTE_DATA_ADDRESS - 7)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_ROM_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_program_status_read_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_MRS_R1_CPSR_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R0_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_negative(true);
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_program_status_read_tail_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R0_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_MRS_R1_CPSR_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_negative(true);
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_program_status_flag_write_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_MSR_CPSR_FLAGS_IMMEDIATE_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R0_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_negative(false);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_program_status_flag_write_tail_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R0_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_MSR_CPSR_FLAGS_IMMEDIATE_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_negative(false);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_word_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_LDR_R1_FROM_R0_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R1_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, ARM_DATA_ADDRESS)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R0_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_LDR_R1_FROM_R0_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, ARM_DATA_ADDRESS)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_immediate_ewram_load_block_test_machine(
    load_opcode: u32,
    base_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, load_opcode);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_pc_literal_ewram_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_LDR_R1_FROM_PC_PLUS_4_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_PC_LITERAL_DATA_ADDRESS, ARM_PC_LITERAL_DATA_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_register_offset_ewram_load_block_test_machine(
    load_opcode: u32,
    base_register_value: u32,
    offset_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, load_opcode);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, offset_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_immediate_ewram_store_block_test_machine(
    store_opcode: u32,
    base_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, store_opcode);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0xA5A5_1234)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_two_immediate_ewram_store_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_STR_R1_TO_R0_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_STR_R1_TO_R0_IMMEDIATE_1024_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0);
    write_word(&mut machine, ARM_DATA_ADDRESS + 0x400, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0xA5A5_1234)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_register_offset_ewram_store_block_test_machine(
    store_opcode: u32,
    base_register_value: u32,
    offset_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, store_opcode);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0xA5A5_1234)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, offset_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_immediate_ewram_halfword_load_block_test_machine(
    load_opcode: u32,
    base_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, load_opcode);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_halfword(&mut machine, ARM_HALFWORD_DATA_ADDRESS, 0x80F0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_immediate_ewram_halfword_store_block_test_machine(
    store_opcode: u32,
    base_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, store_opcode);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_halfword(&mut machine, ARM_HALFWORD_DATA_ADDRESS, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0xA5A5_1234)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_immediate_ime_halfword_store_block_test_machine(
    stored_value: u16,
    interrupt_enable: u16,
    interrupt_request: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_STRH_R1_TO_R0_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), interrupt_enable)?;
            register_bank.request_interrupts(interrupt_request);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0)
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, IME_ADDRESS)?;
            register_file.write_register(1, u32::from(stored_value))?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_audio_halfword_store_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_STRH_R1_TO_R0_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(SOUNDCNT_X_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0080)?;
            memory.store(SOUNDCNT_LO_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x1070)?;
            memory.store(SOUNDCNT_HI_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)?;
            memory.store(SOUND1CNT_HI_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0xF0C0)
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, SOUND1CNT_X_ADDRESS)?;
            register_file.write_register(1, u32::from(SOUND1_RESTART_CONTROL_VALUE))?;
            register_file.write_register(2, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_register_then_audio_byte_store_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_STRB_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(SOUNDCNT_X_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0080)?;
            memory.store(SOUNDCNT_LO_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x1070)?;
            memory.store(SOUNDCNT_HI_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0x0000_0077)?;
            register_file.write_register(2, SOUNDCNT_LO_ADDRESS - 7)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_register_offset_ewram_halfword_store_block_test_machine(
    store_opcode: u32,
    base_register_value: u32,
    offset_register_value: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, store_opcode);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_halfword(&mut machine, ARM_HALFWORD_DATA_ADDRESS, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0xA5A5_1234)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, offset_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_load_multiple_writeback_no_program_counter_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_LDMIA_R0_WRITEBACK_R1_R3_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, THUMB_STACK_FIRST_VALUE);
    write_word(&mut machine, ARM_DATA_ADDRESS + 4, THUMB_STACK_SECOND_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_load_multiple_entry_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_LDMIA_R0_WRITEBACK_R1_R3_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, THUMB_STACK_FIRST_VALUE);
    write_word(&mut machine, ARM_DATA_ADDRESS + 4, THUMB_STACK_SECOND_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_register_then_store_multiple_writeback_no_program_counter_block_test_machine(base_register_value: u32) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_STMIA_R0_WRITEBACK_R1_R3_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, ARM_DATA_ADDRESS, 0);
    write_word(&mut machine, ARM_DATA_ADDRESS + 4, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, base_register_value)?;
            register_file.write_register(1, THUMB_STACK_FIRST_VALUE)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, THUMB_STACK_SECOND_VALUE)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_arm_signed_halfword_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, FIRST_INSTRUCTION_ADDRESS, ARM_LDRSH_R1_FROM_R0_OPCODE);
    write_word(&mut machine, SECOND_INSTRUCTION_ADDRESS, ARM_ADD_R1_OPCODE);
    write_word(&mut machine, THIRD_INSTRUCTION_ADDRESS, ARM_ADD_R2_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ARM_BRANCH_TO_BLOCK_START_OPCODE);
    write_halfword(&mut machine, ARM_HALFWORD_DATA_ADDRESS, 0x80F0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, ARM_HALFWORD_DATA_ADDRESS + 1)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, FIRST_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}

fn build_thumb_word_load_block_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, THUMB_FIRST_INSTRUCTION_ADDRESS, THUMB_LDR_R1_R2_IMMEDIATE_OPCODE);
    write_halfword(&mut machine, THUMB_SECOND_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_THIRD_INSTRUCTION_ADDRESS, THUMB_HIGH_REGISTER_NOP_OPCODE);
    write_halfword(&mut machine, THUMB_BRANCH_INSTRUCTION_ADDRESS, THUMB_BRANCH_TO_BLOCK_START_OPCODE);
    write_word(&mut machine, THUMB_DATA_ADDRESS, 0x2468_ACE0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, THUMB_DATA_ADDRESS - 4)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, THUMB_FIRST_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;

    machine
}
