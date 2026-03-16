use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ArmExecutionMode;

use super::{GbaMachine, arm7tdmi_timing::GbaMachineArm7tdmiFetchKind};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;

#[test]
fn arm_execution_outside_the_bios_reads_the_last_prefetched_bios_word() {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&0xAABB_CCDDu32.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0000_0000, ArmExecutionMode::Arm, None);
            assert_eq!(memory.load(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x1111_2222);
            let _ = memory.finish_instruction_cycle_counting()?;
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, GBA_EWRAM_START_ADDRESS, ArmExecutionMode::Arm, None);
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
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0000_0000, ArmExecutionMode::Thumb, None);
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
            );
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
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0000_0000, ArmExecutionMode::Arm, None);
            assert_eq!(memory.load(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x1111_2222);
            assert_eq!(memory.load(0x0000_0020, Arm7tdmiMemoryAccessWidth::Word)?, 0x5566_7788);
            let _ = memory.finish_instruction_cycle_counting()?;
            Ok(())
        })
        .unwrap();
}
