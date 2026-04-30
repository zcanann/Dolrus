use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ArmExecutionMode;

use super::{GbaMachine, arm7tdmi_sequential_fetch_queue::GbaMachineArm7tdmiPrefetchedOpcodeState, arm7tdmi_timing::GbaMachineArm7tdmiFetchKind};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_DISPLAY_CONTROL_ADDRESS: u32 = 0x0400_0000;
const GBA_HIDDEN_EXWAITCNT_LO_ADDRESS: u32 = 0x0400_0800;
const GBA_HIDDEN_EXWAITCNT_HI_ADDRESS: u32 = 0x0400_0802;

#[test]
fn arm_execution_outside_the_bios_reads_the_last_prefetched_bios_word() {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&0xAABB_CCDDu32.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0000_0000, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x1111_2222);
            let _ = memory.finish_instruction_cycle_counting()?;
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, GBA_EWRAM_START_ADDRESS, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(GBA_EWRAM_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?, 0x0000_0000);
            assert_eq!(memory.load(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0xAABB_CCDD);
            let _ = memory.finish_instruction_cycle_counting()?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn thumb_execution_outside_the_bios_reads_the_last_prefetched_bios_halfword_in_the_low_bits() {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0002].copy_from_slice(&0x1234u16.to_le_bytes());
    bios_bytes[0x0002..0x0004].copy_from_slice(&0xABCDu16.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0000_0000, ArmExecutionMode::Thumb, None)?;
            assert_eq!(memory.load(0x0000_0000, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x1234);
            let _ = memory.finish_instruction_cycle_counting()?;
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(
                GbaMachineArm7tdmiFetchKind::NonSequential,
                GBA_EWRAM_START_ADDRESS,
                ArmExecutionMode::Thumb,
                None,
            )?;
            assert_eq!(memory.load(GBA_EWRAM_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0000);
            assert_eq!(memory.load(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x0000_ABCD);
            let _ = memory.finish_instruction_cycle_counting()?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn execution_inside_the_bios_reads_actual_bios_bytes_instead_of_the_prefetched_shadow() {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&0xAABB_CCDDu32.to_le_bytes());
    bios_bytes[0x0020..0x0024].copy_from_slice(&0x5566_7788u32.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0000_0000, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x1111_2222);
            assert_eq!(memory.load(0x0000_0020, Arm7tdmiMemoryAccessWidth::Word)?, 0x5566_7788);
            let _ = memory.finish_instruction_cycle_counting()?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn hidden_exwaitcnt_halfword_stores_change_following_ewram_fetch_timing() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_HIDDEN_EXWAITCNT_HI_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0C00)?;
            assert_eq!(memory.load(GBA_HIDDEN_EXWAITCNT_HI_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0C00);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, GBA_EWRAM_START_ADDRESS, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(GBA_EWRAM_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?, 0x0000_0000);
            let timing_outcome = memory.finish_instruction_cycle_counting()?;

            assert_eq!(timing_outcome.total_cycle_count(), 8);
            Ok(())
        })
        .unwrap();
}

#[test]
fn hidden_exwaitcnt_word_stores_ignore_the_low_halfword_but_change_following_ewram_fetch_timing() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_HIDDEN_EXWAITCNT_LO_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0x0C00_ABCD)?;
            assert_eq!(memory.load(GBA_HIDDEN_EXWAITCNT_LO_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?, 0x0C00_0020);
            assert_eq!(memory.load(GBA_HIDDEN_EXWAITCNT_HI_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0C00);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, GBA_EWRAM_START_ADDRESS, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(GBA_EWRAM_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?, 0x0000_0000);
            let timing_outcome = memory.finish_instruction_cycle_counting()?;

            assert_eq!(timing_outcome.total_cycle_count(), 8);
            Ok(())
        })
        .unwrap();
}

#[test]
fn hidden_exwaitcnt_byte_stores_are_ignored_by_the_cpu_memory_view() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_HIDDEN_EXWAITCNT_HI_ADDRESS + 1, Arm7tdmiMemoryAccessWidth::Byte, 0x0C)?;
            assert_eq!(memory.load(GBA_HIDDEN_EXWAITCNT_HI_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0D00);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, GBA_EWRAM_START_ADDRESS, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(GBA_EWRAM_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?, 0x0000_0000);
            let timing_outcome = memory.finish_instruction_cycle_counting()?;

            assert_eq!(timing_outcome.total_cycle_count(), 6);
            Ok(())
        })
        .unwrap();
}

#[test]
fn data_byte_loads_preserve_bitmap_vram_upper_mirror_zero_behavior() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(0x0601_0800, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)?;
            memory.store(GBA_DISPLAY_CONTROL_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0003)?;

            assert_eq!(memory.load_data_byte_value(0x0601_0800)?, 0xEF);
            assert_eq!(memory.load_data_byte_value(0x0601_8800)?, 0x00);
            Ok(())
        })
        .unwrap();
}

#[test]
fn materialized_instruction_cycle_counting_matches_cached_fetch_stream_timing() {
    let mut stream_machine = GbaMachine::new().unwrap();
    let mut materialized_machine = GbaMachine::new().unwrap();
    let opcode_bits = 0xE1A0_0000;

    let stream_timing_outcome = stream_machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, GBA_EWRAM_START_ADDRESS, ArmExecutionMode::Arm, None)?;
            assert_eq!(
                memory.load_current_opcode_bits(
                    GBA_EWRAM_START_ADDRESS,
                    ArmExecutionMode::Arm,
                    Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(opcode_bits)),
                )?,
                opcode_bits
            );
            memory.finish_instruction_cycle_counting()
        })
        .unwrap();

    let materialized_timing_outcome = materialized_machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_materialized_instruction_cycle_counting(
                GbaMachineArm7tdmiFetchKind::NonSequential,
                GBA_EWRAM_START_ADDRESS,
                ArmExecutionMode::Arm,
                None,
            )?;
            memory.record_materialized_current_opcode_fetch()?;
            memory.finish_instruction_cycle_counting()
        })
        .unwrap();

    assert_eq!(materialized_timing_outcome, stream_timing_outcome);
    assert!(
        materialized_machine
            .arm7tdmi_instruction_runtime_state
            .is_idle()
    );
}

#[test]
fn dropping_execution_context_resets_dirty_instruction_runtime_state() {
    let mut machine = GbaMachine::new().unwrap();

    assert!(machine.arm7tdmi_instruction_runtime_state.is_idle());

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, GBA_EWRAM_START_ADDRESS, ArmExecutionMode::Arm, None)?;
            Ok(())
        })
        .unwrap();

    assert!(machine.arm7tdmi_instruction_runtime_state.is_idle());
}
