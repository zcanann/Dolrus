use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_GENERAL_REGISTER_COUNT, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};

use super::{
    ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT, ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT, GbaMachineArm7tdmiMachineWorkRamWriteContext,
    GbaMachineArm7tdmiRecentControlTransfer, GbaMachineArm7tdmiRecentControlTransferHistory, GbaMachineArm7tdmiRecentDataLoadHistory,
    GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory, GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory,
    GbaMachineArm7tdmiRecentProgramStatusRegisterHistory, GbaMachineArm7tdmiRecentWorkRamWriteHistory, GbaMachineArm7tdmiTrackedDataLoadHistory,
    GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
};
use crate::GbaMachine;
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

#[test]
fn recent_control_transfer_history_keeps_only_the_most_recent_entries() {
    let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();

    for instruction_index in 0..10u32 {
        recent_control_transfer_history.record_control_transfer(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0000 + instruction_index * 4,
            0xEA00_0000 + instruction_index,
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0200_0000 + instruction_index * 2,
        );
    }

    let formatted_history = recent_control_transfer_history.format_for_error();

    assert!(!formatted_history.contains("0x08000000"));
    assert!(!formatted_history.contains("0x08000004"));
    assert!(formatted_history.contains("0x08000008"));
    assert!(formatted_history.contains("-> Thumb 0x02000012"));
}

#[test]
fn recent_control_transfer_target_windows_keep_every_recent_unique_target_in_history_order() {
    let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();

    recent_control_transfer_history.record_control_transfer(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0000,
        0xEA00_0001,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0100,
    );
    recent_control_transfer_history.record_control_transfer(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0004,
        0xEA00_0002,
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0200_0200,
    );
    recent_control_transfer_history.record_control_transfer(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0200_0200,
        0x0000_E000,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0100,
    );
    recent_control_transfer_history.record_control_transfer(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0008,
        0xEA00_0003,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0300,
    );

    let recent_unique_target_transfers = recent_control_transfer_history.recent_unique_target_transfers();

    assert_eq!(
        recent_unique_target_transfers,
        vec![
            GbaMachineArm7tdmiRecentControlTransfer {
                source_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                source_instruction_address: 0x0200_0004,
                source_opcode_bits: 0xEA00_0002,
                target_execution_mode: emulation_arm_core::ArmExecutionMode::Thumb,
                target_instruction_address: 0x0200_0200,
            },
            GbaMachineArm7tdmiRecentControlTransfer {
                source_execution_mode: emulation_arm_core::ArmExecutionMode::Thumb,
                source_instruction_address: 0x0200_0200,
                source_opcode_bits: 0x0000_E000,
                target_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                target_instruction_address: 0x0200_0100,
            },
            GbaMachineArm7tdmiRecentControlTransfer {
                source_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                source_instruction_address: 0x0200_0008,
                source_opcode_bits: 0xEA00_0003,
                target_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                target_instruction_address: 0x0200_0300,
            },
        ]
    );
}

#[test]
fn recent_hle_software_interrupt_history_keeps_only_the_most_recent_entries() {
    let mut recent_hle_software_interrupt_history = GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new();

    for instruction_index in 0..10u32 {
        recent_hle_software_interrupt_history.record_software_interrupt(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_0000 + instruction_index * 2,
            GbaMachineHleSoftwareInterrupt::Sqrt { input: instruction_index },
        );
    }

    let formatted_history = recent_hle_software_interrupt_history.format_for_error();

    assert!(!formatted_history.contains("0x08000000"));
    assert!(!formatted_history.contains("0x08000002"));
    assert!(formatted_history.contains("0x08000004"));
    assert!(formatted_history.contains("Sqrt { input: 9 }"));
}

#[test]
fn recent_hle_software_interrupt_history_coalesces_consecutive_duplicate_entries() {
    let mut recent_hle_software_interrupt_history = GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new();

    recent_hle_software_interrupt_history.record_software_interrupt(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_0010,
        GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
    );
    recent_hle_software_interrupt_history.record_software_interrupt(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_0010,
        GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
    );
    recent_hle_software_interrupt_history.record_software_interrupt(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_0010,
        GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
    );

    let formatted_history = recent_hle_software_interrupt_history.format_for_error();

    assert_eq!(formatted_history.matches("VBlankIntrWait").count(), 1);
    assert!(formatted_history.contains("VBlankIntrWait (x3)"));
}

#[test]
fn recent_program_status_register_history_keeps_only_the_most_recent_entries() {
    let mut recent_program_status_register_history = GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new();

    for instruction_index in 0..10u32 {
        recent_program_status_register_history.record_program_status_register_change(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + instruction_index * 4,
            0xE350_0000 + instruction_index,
            0x0000_001F,
            0x4000_001F + instruction_index,
            None,
            None,
        );
    }

    let formatted_history = recent_program_status_register_history.format_for_error();

    assert!(!formatted_history.contains("0x02000000"));
    assert!(!formatted_history.contains("0x02000004"));
    assert!(formatted_history.contains("0x02000008"));
    assert!(formatted_history.contains("cpsr 0x0000001F -> 0x40000028"));
}

#[test]
fn recent_program_status_register_history_ignores_unchanged_entries() {
    let mut recent_program_status_register_history = GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new();

    recent_program_status_register_history.record_program_status_register_change(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_0000,
        0x0000_D000,
        0x6000_001F,
        0x6000_001F,
        Some(0xA000_001F),
        Some(0xA000_001F),
    );

    assert_eq!(
        recent_program_status_register_history.format_for_error(),
        "recent program status register changes: none"
    );
}

#[test]
fn recent_data_load_history_keeps_only_the_most_recent_entries() {
    let mut recent_data_load_history = GbaMachineArm7tdmiRecentDataLoadHistory::new();

    for instruction_index in 0..18u32 {
        recent_data_load_history.record_load(
            u64::from(instruction_index),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + instruction_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000 + instruction_index * 4,
            0xA0A0_0000 + instruction_index,
        );
    }

    let formatted_history = recent_data_load_history.format_for_error();

    assert!(!formatted_history.contains("0x02000000: load32 0x02001000"));
    assert!(!formatted_history.contains("0x02000004: load32 0x02001004"));
    assert!(formatted_history.contains("0x02000008: load32 0x02001008"));
    assert!(formatted_history.contains("0x02000044: load32 0x02001044"));
}

#[test]
fn tracked_data_load_history_keeps_the_latest_load_for_each_instruction() {
    let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();

    tracked_data_load_history.record_load(
        0,
        &[0; ARM_GENERAL_REGISTER_COUNT],
        &[None; ARM_GENERAL_REGISTER_COUNT],
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BB4,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E64,
        0x0000_7E70,
    );
    tracked_data_load_history.record_load(
        1,
        &[0; ARM_GENERAL_REGISTER_COUNT],
        &[None; ARM_GENERAL_REGISTER_COUNT],
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BB4,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E64,
        0x0000_0000,
    );

    let latest_load = tracked_data_load_history
        .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
        .unwrap();

    assert_eq!(latest_load.address, 0x0300_7E64);
    assert_eq!(latest_load.value, 0x0000_0000);
}

#[test]
fn tracked_data_load_history_preserves_exact_sequence_instances_for_repeated_instructions() {
    let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();

    tracked_data_load_history.record_load(
        17,
        &[0x0200_0300, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[None; ARM_GENERAL_REGISTER_COUNT],
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BB4,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0000_0BB0,
        0x0000_1234,
    );
    tracked_data_load_history.record_load(
        41,
        &[0x0200_0400, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[None; ARM_GENERAL_REGISTER_COUNT],
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BB4,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0000_0BB2,
        0x0000_5678,
    );

    let earlier_load = tracked_data_load_history
        .load_for_instruction_sequence_number(17)
        .unwrap();
    let later_load = tracked_data_load_history
        .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
        .unwrap();

    assert_eq!(earlier_load.address, 0x0000_0BB0);
    assert_eq!(earlier_load.value, 0x0000_1234);
    assert_eq!(later_load.instruction_sequence_number, 41);
    assert_eq!(later_load.address, 0x0000_0BB2);
    assert_eq!(later_load.value, 0x0000_5678);
}

#[test]
fn tracked_data_load_history_preserves_latest_loads_after_exact_history_eviction() {
    let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();

    tracked_data_load_history.record_load(
        0,
        &[0; ARM_GENERAL_REGISTER_COUNT],
        &[None; ARM_GENERAL_REGISTER_COUNT],
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BB4,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0000_0BB0,
        0x0000_1234,
    );

    for instruction_index in 0..super::ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT as u32 {
        tracked_data_load_history.record_load(
            instruction_index as u64 + 1,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + instruction_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_8000 + instruction_index * 4,
            0xABCD_0000 + instruction_index,
        );
    }

    let latest_load = tracked_data_load_history
        .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
        .unwrap();

    assert_eq!(latest_load.instruction_sequence_number, 0);
    assert_eq!(latest_load.address, 0x0000_0BB0);
    assert_eq!(latest_load.value, 0x0000_1234);
    assert!(
        tracked_data_load_history
            .load_for_instruction_sequence_number(0)
            .is_none()
    );
}

#[test]
fn tracked_data_load_history_preserves_register_value_source_snapshots_after_later_register_changes() {
    let mut execution_diagnostics = super::GbaMachineArm7tdmiExecutionDiagnostics::new();
    execution_diagnostics.record_register_changes(
        1,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0004,
        0xE3A0_00BB,
        None,
        &[0; ARM_GENERAL_REGISTER_COUNT],
        &[0x0000_0BB0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );
    let register_value_sources = execution_diagnostics.latest_general_register_value_sources;

    for instruction_index in 0..32u64 {
        execution_diagnostics.record_register_changes(
            instruction_index + 2,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0100 + instruction_index as u32 * 4,
            0xE3A0_1000,
            None,
            &[
                0,
                instruction_index as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            &[
                0,
                instruction_index as u32 + 1,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
        );
    }

    let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();
    tracked_data_load_history.record_load(
        10,
        &[0x0000_0BB0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &register_value_sources,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BB4,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0000_0BB0,
        0,
    );

    let latest_load = tracked_data_load_history
        .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
        .unwrap();

    assert_eq!(
        latest_load.instruction_general_register_value_sources[0]
            .unwrap()
            .instruction_address,
        0x0200_0004
    );
}

#[test]
fn recent_general_register_write_history_formats_hle_contexts() {
    let mut recent_general_register_write_history = GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory::new();

    recent_general_register_write_history.record_register_changes(
        0,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0800_0000,
        0xEF00_000B,
        Some(GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0200,
            control: 0x0400_0001,
        }),
        &[0; ARM_GENERAL_REGISTER_COUNT],
        &[0x1234_5678, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );

    let formatted_history = recent_general_register_write_history.format_for_error();

    assert!(formatted_history.contains("recent general register writes:"));
    assert!(formatted_history.contains("Arm 0x08000000 HLE CpuSet: 0xEF00000B r0 0x00000000 -> 0x12345678"));
}

#[test]
fn recent_general_register_write_history_keeps_only_the_most_recent_entries() {
    let mut recent_general_register_write_history = GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory::new();

    for instruction_index in 0..(super::ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT as u32 + 2) {
        recent_general_register_write_history.record_register_changes(
            u64::from(instruction_index),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + instruction_index * 4,
            0xE1A0_0000,
            None,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[instruction_index, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        );
    }

    let formatted_history = recent_general_register_write_history.format_for_error();

    assert!(!formatted_history.contains("0x02000000"));
    assert!(!formatted_history.contains("0x02000004"));
    assert!(formatted_history.contains("0x02000008"));
}

#[test]
fn current_stack_base_register_value_sources_report_live_register_provenance() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(11, 0x0300_7E1A)?;
            register_file.write_register(13, 0x0300_7DD2)
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0300_2680, Arm7tdmiMemoryAccessWidth::Word, 0xE581_2000)
        .unwrap();
    machine
        .memory_map
        .store(0x0300_2698, Arm7tdmiMemoryAccessWidth::Word, 0xE591_B000)
        .unwrap();

    let mut source_execution_diagnostics = super::GbaMachineArm7tdmiExecutionDiagnostics::new();
    source_execution_diagnostics.record_register_changes(
        29,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2670,
        0xE3A0_1D7D,
        None,
        &[0; ARM_GENERAL_REGISTER_COUNT],
        &[0, 0x0300_7DE4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );
    source_execution_diagnostics.record_register_changes(
        30,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2674,
        0xE1A0_200B,
        None,
        &[
            0,
            0x0300_7DE4,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0,
            0,
            0,
            0,
        ],
        &[
            0,
            0x0300_7DE4,
            0x0300_7E1A,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0,
            0,
            0,
            0,
        ],
    );
    let store_register_value_sources = source_execution_diagnostics.latest_general_register_value_sources;
    let store_instruction_general_register_values = [
        0,
        0x0300_7DE4,
        0x0300_7E1A,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7E1E,
        0,
        0x0300_7DD2,
        0,
        0x0300_2688,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(31),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2680,
            &store_instruction_general_register_values,
            &store_register_value_sources,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0300_7E1A,
        );

    let load_instruction_general_register_values = [
        0,
        0x0300_7DE4,
        0x0300_7E1A,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7E1E,
        0,
        0x0300_7DD2,
        0,
        0x0300_26A0,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            32,
            &load_instruction_general_register_values,
            &store_register_value_sources,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2698,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0300_7E1A,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        32,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2698,
        0xE591_B000,
        None,
        &[
            0,
            0x0300_7DE4,
            0x0300_7E1A,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0,
            0x0300_7DD2,
            0,
            0x0300_2698,
        ],
        &[
            0,
            0x0300_7DE4,
            0x0300_7E1A,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0,
            0x0300_7DD2,
            0,
            0x0300_2698,
        ],
    );

    let formatted_sources = machine.format_arm7tdmi_current_stack_base_register_value_sources();

    assert!(formatted_sources.contains("current stack-base register value sources:"));
    assert!(formatted_sources.contains("r11=0x03007E1A"));
    assert!(formatted_sources.contains("Arm 0x03002698: 0xE591B000 r11 0x03007E1E -> 0x03007E1A"));
    assert!(formatted_sources.contains("source load: Arm 0x03002698: load32 0x03007DE4 -> 0x03007E1A"));
    assert!(formatted_sources.contains("source write: Arm 0x03002680: store32 0x03007DE4 <- 0x03007E1A"));
    assert!(formatted_sources.contains("r13=0x03007DD2"));
}

#[test]
fn current_stack_base_register_value_sources_report_unaligned_word_load_rotation_details() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(11, 0x7DEE_0300)?;
            register_file.write_register(13, 0x0300_7DD2)
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0300_2680, Arm7tdmiMemoryAccessWidth::Word, 0xE581_2000)
        .unwrap();
    machine
        .memory_map
        .store(0x0300_2698, Arm7tdmiMemoryAccessWidth::Word, 0xE591_B000)
        .unwrap();

    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(31),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2680,
            &[
                0,
                0x0300_7DE4,
                0x0300_7DEE,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0x0300_7E1A,
                0,
                0x0300_7DD2,
                0,
                0x0300_2688,
            ],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0300_7DEE,
        );

    let load_instruction_general_register_values = [
        0,
        0x0300_7DE6,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7E1E,
        0,
        0x0300_7DD2,
        0,
        0x0300_26A0,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            32,
            &load_instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2698,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE6,
            0x7DEE_0300,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        32,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2698,
        0xE591_B000,
        None,
        &load_instruction_general_register_values,
        &[
            0,
            0x0300_7DE6,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x7DEE_0300,
            0,
            0x0300_7DD2,
            0,
            0x0300_26A0,
        ],
    );

    let formatted_sources = machine.format_arm7tdmi_current_stack_base_register_value_sources();

    assert!(formatted_sources.contains("r11=0x7DEE0300"));
    assert!(formatted_sources.contains("source load: Arm 0x03002698: load32 0x03007DE6 -> 0x7DEE0300"));
    assert!(
        formatted_sources
            .contains("alignment detail: unaligned load32 at 0x03007DE6 used aligned source 0x03007DE4, raw 0x03007DEE, rotate-right 16 -> 0x7DEE0300")
    );
    assert!(formatted_sources.contains("source write: Arm 0x03002680: store32 0x03007DE4 <- 0x03007DEE"));
}

#[test]
fn current_stack_base_register_value_sources_preserve_arithmetic_source_snapshots() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(11, 0x0300_7E1A)?;
            register_file.write_register(12, 0x0000_0078)
        })
        .unwrap();

    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        10,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2448,
        0xE1A0_C00D,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0,
            0x0300_2450,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0x0300_7E1E,
            0,
            0x0300_2450,
        ],
    );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        11,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2574,
        0xE24C_B004,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0x0300_7E1E,
            0x0300_7E1E,
            0,
            0x0300_257C,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0x0300_7E1E,
            0x0300_7E1E,
            0,
            0x0300_257C,
        ],
    );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        12,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2600,
        0xE3A0_C078,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0x0300_7E1E,
            0x0300_7E1E,
            0,
            0x0300_2608,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0x0000_0078,
            0x0300_7E1E,
            0,
            0x0300_2608,
        ],
    );

    let formatted_sources = machine.format_arm7tdmi_current_stack_base_register_value_sources();

    assert!(formatted_sources.contains("r11=0x03007E1A"));
    assert!(formatted_sources.contains("Arm 0x03002574: 0xE24CB004 r11 0x03007E1E -> 0x03007E1A"));
    assert!(formatted_sources.contains("provenance: sub r11, r12, #0x4; pre r12=0x03007E1E, result r11=0x03007E1A"));
    assert!(formatted_sources.contains("source register source: Arm 0x03002448: 0xE1A0C00D r12 0x00000000 -> 0x03007E1E"));
}

#[test]
fn current_stack_base_register_value_sources_report_block_transfer_writeback_provenance() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(11, 0x0300_7DCA)?;
            register_file.write_register(13, 0x0300_7DD2)
        })
        .unwrap();

    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        19,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2440,
        0xE1A0_D00B,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DCA,
            0,
            0,
            0,
            0x0300_2448,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DCA,
            0,
            0x0300_7DCA,
            0,
            0x0300_2448,
        ],
    );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        20,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_244C,
        0xE8BD_0030,
        None,
        &[
            0,
            0,
            0,
            0,
            0x1111_1111,
            0x2222_2222,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DCA,
            0,
            0x0300_7DCA,
            0,
            0x0300_2454,
        ],
        &[
            0,
            0,
            0,
            0,
            0xAAAA_AAAA,
            0xBBBB_BBBB,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DCA,
            0,
            0x0300_7DD2,
            0,
            0x0300_2454,
        ],
    );

    let formatted_sources = machine.format_arm7tdmi_current_stack_base_register_value_sources();

    assert!(formatted_sources.contains("r13=0x03007DD2"));
    assert!(formatted_sources.contains("Arm 0x0300244C: 0xE8BD0030 r13 0x03007DCA -> 0x03007DD2"));
    assert!(formatted_sources.contains("provenance: ldmia r13!, {r4-r5}; pre r13=0x03007DCA, writeback r13=0x03007DD2"));
    assert!(formatted_sources.contains("base register source: Arm 0x03002440: 0xE1A0D00B r13 0x00000000 -> 0x03007DCA"));
}

#[test]
fn recent_misaligned_stack_base_register_writes_report_retained_r11_and_r13_sources() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(11, 0x0300_7E1A)?;
            register_file.write_register(13, 0x0300_7DD2)
        })
        .unwrap();

    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        10,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2448,
        0xE1A0_C00D,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0,
            0x0300_2450,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0x0300_7E1E,
            0,
            0x0300_2450,
        ],
    );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        11,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2574,
        0xE24C_B004,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1E,
            0x0300_7E1E,
            0x0300_7E1E,
            0,
            0x0300_257C,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0x0300_7E1E,
            0x0300_7E1E,
            0,
            0x0300_257C,
        ],
    );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        12,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_244C,
        0xE8BD_0030,
        None,
        &[
            0,
            0,
            0,
            0,
            0x1111_1111,
            0x2222_2222,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0x0300_7E1E,
            0x0300_7DCA,
            0,
            0x0300_2454,
        ],
        &[
            0,
            0,
            0,
            0,
            0xAAAA_AAAA,
            0xBBBB_BBBB,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0x0300_7E1E,
            0x0300_7DD2,
            0,
            0x0300_2454,
        ],
    );

    let formatted_history = machine.format_arm7tdmi_recent_misaligned_stack_base_register_writes();

    assert!(formatted_history.contains("retained misaligned stack-base register writes:"));
    assert!(formatted_history.contains("current registers: r11=0x03007E1A, r13=0x03007DD2"));
    assert!(formatted_history.contains("Arm 0x03002574: 0xE24CB004 r11 0x03007E1E -> 0x03007E1A"));
    assert!(formatted_history.contains("provenance: sub r11, r12, #0x4; pre r12=0x03007E1E, result r11=0x03007E1A"));
    assert!(formatted_history.contains("Arm 0x0300244C: 0xE8BD0030 r13 0x03007DCA -> 0x03007DD2"));
    assert!(formatted_history.contains("provenance: ldmia r13!, {r4-r5}; pre r13=0x03007DCA, writeback r13=0x03007DD2"));
}

#[test]
fn recent_misaligned_stack_base_register_writes_survive_general_history_eviction() {
    const MISALIGNED_STACK_WRITE_TEST_ADDRESS: u32 = 0x0800_0000;

    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        1,
        emulation_arm_core::ArmExecutionMode::Arm,
        MISALIGNED_STACK_WRITE_TEST_ADDRESS,
        0xE24D_D00E,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E40,
            0,
            MISALIGNED_STACK_WRITE_TEST_ADDRESS + 8,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E32,
            0,
            MISALIGNED_STACK_WRITE_TEST_ADDRESS + 8,
        ],
    );

    for instruction_index in 0..(ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT as u64 + 8) {
        let instruction_address = 0x0200_1000u32.wrapping_add((instruction_index as u32).wrapping_mul(4));
        machine.arm7tdmi_execution_diagnostics.record_register_changes(
            instruction_index + 2,
            emulation_arm_core::ArmExecutionMode::Arm,
            instruction_address,
            0xE280_0001,
            None,
            &[
                instruction_index as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instruction_address + 8,
            ],
            &[
                instruction_index as u32 + 1,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instruction_address + 8,
            ],
        );
    }

    assert!(
        !machine
            .arm7tdmi_execution_diagnostics
            .tracked_general_register_write_history
            .contains_instruction_address(MISALIGNED_STACK_WRITE_TEST_ADDRESS)
    );

    let formatted_history = machine.format_arm7tdmi_recent_misaligned_stack_base_register_writes();

    assert!(formatted_history.contains("current registers: none"));
    assert!(formatted_history.contains("Arm 0x08000000: 0xE24DD00E r13 0x03007E40 -> 0x03007E32"));
    assert!(formatted_history.contains("provenance: sub r13, r13, #0xE; pre r13=0x03007E40, result r13=0x03007E32"));
}

#[test]
fn retained_stack_base_alignment_transitions_survive_general_history_eviction() {
    const ALIGNMENT_TRANSITION_TEST_ADDRESS: u32 = 0x0800_0000;

    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        1,
        emulation_arm_core::ArmExecutionMode::Arm,
        ALIGNMENT_TRANSITION_TEST_ADDRESS,
        0xE24D_D00E,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E40,
            0,
            ALIGNMENT_TRANSITION_TEST_ADDRESS + 8,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E42,
            0,
            ALIGNMENT_TRANSITION_TEST_ADDRESS + 8,
        ],
    );

    for instruction_index in 0..(ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT as u64 + 8) {
        let instruction_address = 0x0200_2000u32.wrapping_add((instruction_index as u32).wrapping_mul(4));
        machine.arm7tdmi_execution_diagnostics.record_register_changes(
            instruction_index + 2,
            emulation_arm_core::ArmExecutionMode::Arm,
            instruction_address,
            0xE280_0001,
            None,
            &[
                instruction_index as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instruction_address + 8,
            ],
            &[
                instruction_index as u32 + 1,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instruction_address + 8,
            ],
        );
    }

    let formatted_history = machine.format_arm7tdmi_recent_misaligned_stack_base_register_writes();

    assert!(formatted_history.contains("retained alignment transitions:"));
    assert!(formatted_history.contains("Arm 0x08000000: 0xE24DD00E r13 0x03007E40 -> 0x03007E42"));
    assert!(formatted_history.contains("provenance: sub r13, r13, #0xE; pre r13=0x03007E40, result r13=0x03007E42"));
}

#[test]
fn retained_stack_base_alignment_transitions_preserve_banked_stack_pointer_swap_provenance_after_status_history_eviction() {
    const BANK_SWAP_TEST_ADDRESS: u32 = 0x0300_07F4;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .record_program_status_register_change(
            emulation_arm_core::ArmExecutionMode::Arm,
            BANK_SWAP_TEST_ADDRESS,
            0xE129_F003,
            u32::from(ArmPrivilegeMode::Irq.bits()),
            u32::from(ArmPrivilegeMode::System.bits()),
            Some(u32::from(ArmPrivilegeMode::System.bits())),
            Some(u32::from(ArmPrivilegeMode::System.bits())),
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        1,
        emulation_arm_core::ArmExecutionMode::Arm,
        BANK_SWAP_TEST_ADDRESS,
        0xE129_F003,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7FA0,
            0,
            BANK_SWAP_TEST_ADDRESS + 8,
        ],
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E66,
            0,
            BANK_SWAP_TEST_ADDRESS + 8,
        ],
    );

    for instruction_index in 0..(super::ARM7TDMI_RECENT_PROGRAM_STATUS_REGISTER_HISTORY_LIMIT as u32 + 2) {
        machine
            .arm7tdmi_execution_diagnostics
            .record_program_status_register_change(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_4000 + instruction_index * 4,
                0xE1A0_0000 + instruction_index,
                u32::from(ArmPrivilegeMode::System.bits()),
                u32::from(ArmPrivilegeMode::System.bits()) | 0x4000_0000,
                None,
                None,
            );
    }

    let formatted_history = machine.format_arm7tdmi_recent_misaligned_stack_base_register_writes();

    assert!(formatted_history.contains("Arm 0x030007F4: 0xE129F003 r13 0x03007FA0 -> 0x03007E66"));
    assert!(
        formatted_history.contains(
            "provenance: banked stack-pointer swap after CPSR privilege mode change Irq(0x12) -> System(0x1F); r13 switched 0x03007FA0 -> 0x03007E66"
        )
    );
}

#[test]
fn retained_stack_base_alignment_transitions_preserve_load_derived_stack_base_provenance() {
    const SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0200_0100;
    const LOAD_TEST_ADDRESS: u32 = 0x0300_0100;
    const LOADED_STACK_BASE_VALUE: u32 = 0x0300_7E1A;
    const STACK_BASE_SOURCE_ADDRESS: u32 = 0x0300_7E20;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .store(LOAD_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE590_B000)
        .unwrap();

    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(0),
            emulation_arm_core::ArmExecutionMode::Arm,
            SOURCE_WRITE_TEST_ADDRESS,
            &[
                STACK_BASE_SOURCE_ADDRESS,
                0,
                LOADED_STACK_BASE_VALUE,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                SOURCE_WRITE_TEST_ADDRESS + 8,
            ],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Word,
            STACK_BASE_SOURCE_ADDRESS,
            LOADED_STACK_BASE_VALUE,
        );

    let instruction_general_register_values = [
        STACK_BASE_SOURCE_ADDRESS,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        LOAD_TEST_ADDRESS + 8,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            1,
            &instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            LOAD_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            STACK_BASE_SOURCE_ADDRESS,
            LOADED_STACK_BASE_VALUE,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        1,
        emulation_arm_core::ArmExecutionMode::Arm,
        LOAD_TEST_ADDRESS,
        0xE590_B000,
        None,
        &instruction_general_register_values,
        &[
            STACK_BASE_SOURCE_ADDRESS,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            LOADED_STACK_BASE_VALUE,
            0,
            0,
            0,
            LOAD_TEST_ADDRESS + 8,
        ],
    );

    let formatted_history = machine.format_arm7tdmi_recent_misaligned_stack_base_register_writes();

    assert!(formatted_history.contains("Arm 0x03000100: 0xE590B000 r11 0x00000000 -> 0x03007E1A"));
    assert!(formatted_history.contains("provenance: loaded r11 from memory via Arm 0x03000100: load32 0x03007E20 -> 0x03007E1A"));
    assert!(formatted_history.contains("load provenance: ldr r11, [r0, +#0x0]; pre r0=0x03007E20, effective 0x03007E20, loaded r11=0x03007E1A"));
    assert!(formatted_history.contains("source write: Arm 0x02000100: store32 0x03007E20 <- 0x03007E1A"));
}

#[test]
fn retained_stack_base_alignment_transitions_preserve_watched_stack_source_writes_across_general_history_eviction() {
    const SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0200_0100;
    const LOAD_TEST_ADDRESS: u32 = 0x0300_0100;
    const LATER_STACK_WRITE_TEST_ADDRESS: u32 = 0x0200_0200;
    const STACK_BASE_SOURCE_ADDRESS: u32 = 0x0300_7DCC;
    const LOADED_STACK_BASE_VALUE: u32 = 0x0300_7E1A;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .store(SOURCE_WRITE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE580_B000)
        .unwrap();
    machine
        .memory_map
        .store(LOAD_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE590_B000)
        .unwrap();

    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(78),
            emulation_arm_core::ArmExecutionMode::Arm,
            SOURCE_WRITE_TEST_ADDRESS,
            &[
                STACK_BASE_SOURCE_ADDRESS,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                LOADED_STACK_BASE_VALUE,
                0,
                0,
                0,
                SOURCE_WRITE_TEST_ADDRESS + 8,
            ],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Word,
            STACK_BASE_SOURCE_ADDRESS,
            LOADED_STACK_BASE_VALUE,
        );

    for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u64 {
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .record_write_with_instruction_snapshot(
                Some(100 + write_index),
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_1000u32.wrapping_add((write_index as u32).wrapping_mul(4)),
                &[0; ARM_GENERAL_REGISTER_COUNT],
                &[None; ARM_GENERAL_REGISTER_COUNT],
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_2000u32.wrapping_add((write_index as u32).wrapping_mul(4)),
                0xABCD_0000u32.wrapping_add(write_index as u32),
            );
    }

    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(4_500),
            emulation_arm_core::ArmExecutionMode::Arm,
            LATER_STACK_WRITE_TEST_ADDRESS,
            &[
                STACK_BASE_SOURCE_ADDRESS,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0x0200_163E,
                0,
                0,
                0,
                LATER_STACK_WRITE_TEST_ADDRESS + 8,
            ],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Word,
            STACK_BASE_SOURCE_ADDRESS,
            0x0200_163E,
        );

    let instruction_general_register_values = [
        STACK_BASE_SOURCE_ADDRESS,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        LOAD_TEST_ADDRESS + 8,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            80,
            &instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            LOAD_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            STACK_BASE_SOURCE_ADDRESS,
            LOADED_STACK_BASE_VALUE,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        80,
        emulation_arm_core::ArmExecutionMode::Arm,
        LOAD_TEST_ADDRESS,
        0xE590_B000,
        None,
        &instruction_general_register_values,
        &[
            STACK_BASE_SOURCE_ADDRESS,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            LOADED_STACK_BASE_VALUE,
            0,
            0,
            0,
            LOAD_TEST_ADDRESS + 8,
        ],
    );

    let formatted_history = machine.format_arm7tdmi_recent_misaligned_stack_base_register_writes();

    assert!(formatted_history.contains("Arm 0x03000100: 0xE590B000 r11 0x00000000 -> 0x03007E1A"));
    assert!(formatted_history.contains("source write: Arm 0x02000100: store32 0x03007DCC <- 0x03007E1A"));
    assert!(!formatted_history.contains("source write: none before load; latest retained write is later:"));
    assert!(formatted_history.contains("retained source-region writes for 0x03007DCC..0x03007DCF:"));
    assert!(formatted_history.contains("before load:"));
    assert!(formatted_history.contains("Arm 0x02000100: store32 0x03007DCC <- 0x03007E1A"));
    assert!(formatted_history.contains("after load:"));
    assert!(formatted_history.contains("Arm 0x02000200: store32 0x03007DCC <- 0x0200163E"));
}

#[test]
fn current_stack_base_register_value_sources_preserve_retained_stack_base_source_provenance_after_general_history_eviction() {
    const FIRST_STACK_WRITE_TEST_ADDRESS: u32 = 0x0800_0000;
    const FINAL_STACK_POINTER_VALUE: u32 = 0x0300_7E22;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, FINAL_STACK_POINTER_VALUE))
        .unwrap();

    let stack_pointer_values = [
        0x0300_7E40,
        0x0300_7E32,
        0x0300_7E2E,
        0x0300_7E2A,
        0x0300_7E26,
        FINAL_STACK_POINTER_VALUE,
    ];
    let stack_pointer_opcodes = [0xE24D_D00E, 0xE24D_D004, 0xE24D_D004, 0xE24D_D004, 0xE24D_D004];

    for stack_write_index in 0..stack_pointer_opcodes.len() {
        let instruction_address = FIRST_STACK_WRITE_TEST_ADDRESS + (stack_write_index as u32 * 4);

        let mut previous_general_register_values = [0u32; ARM_GENERAL_REGISTER_COUNT];
        previous_general_register_values[13] = stack_pointer_values[stack_write_index];
        previous_general_register_values[15] = instruction_address + 8;

        let mut current_general_register_values = previous_general_register_values;
        current_general_register_values[13] = stack_pointer_values[stack_write_index + 1];

        machine.arm7tdmi_execution_diagnostics.record_register_changes(
            stack_write_index as u64 + 1,
            emulation_arm_core::ArmExecutionMode::Arm,
            instruction_address,
            stack_pointer_opcodes[stack_write_index],
            None,
            &previous_general_register_values,
            &current_general_register_values,
        );
    }

    for instruction_index in 0..(ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT as u64 + 8) {
        let instruction_address = 0x0200_1000u32.wrapping_add((instruction_index as u32).wrapping_mul(4));
        machine.arm7tdmi_execution_diagnostics.record_register_changes(
            instruction_index + 10,
            emulation_arm_core::ArmExecutionMode::Arm,
            instruction_address,
            0xE280_0001,
            None,
            &[
                instruction_index as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instruction_address + 8,
            ],
            &[
                instruction_index as u32 + 1,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instruction_address + 8,
            ],
        );
    }

    assert!(
        !machine
            .arm7tdmi_execution_diagnostics
            .tracked_general_register_write_history
            .contains_instruction_address(FIRST_STACK_WRITE_TEST_ADDRESS)
    );

    let formatted_sources = machine.format_arm7tdmi_current_stack_base_register_value_sources();

    assert!(formatted_sources.contains("current stack-base register value sources:"));
    assert!(formatted_sources.contains("r13=0x03007E22"));
    assert!(formatted_sources.contains("Arm 0x08000010: 0xE24DD004 r13 0x03007E26 -> 0x03007E22"));
    assert!(formatted_sources.contains("Arm 0x08000000: 0xE24DD00E r13 0x03007E40 -> 0x03007E32"));
    assert!(formatted_sources.contains("provenance: sub r13, r13, #0xE; pre r13=0x03007E40, result r13=0x03007E32"));
}

#[test]
fn recent_work_ram_write_history_keeps_only_the_most_recent_ram_entries() {
    let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

    for instruction_index in 0..18u32 {
        recent_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + instruction_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000 + instruction_index * 4,
            0xA0A0_0000 + instruction_index,
        );
    }

    let formatted_history = recent_work_ram_write_history.format_for_error();

    assert!(!formatted_history.contains("0x02000000: store32 0x02001000"));
    assert!(!formatted_history.contains("0x02000004: store32 0x02001004"));
    assert!(formatted_history.contains("0x02000008: store32 0x02001008"));
    assert!(formatted_history.contains("0x02000044: store32 0x02001044"));
}

#[test]
fn recent_work_ram_write_history_formats_mirrored_addresses_with_canonical_targets() {
    let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

    recent_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0060,
        Arm7tdmiMemoryAccessWidth::Word,
        0x02FC_0C64,
        0x1234_5678,
    );

    let formatted_history = recent_work_ram_write_history.format_for_error();

    assert!(formatted_history.contains("Arm 0x03000060: store32 0x02FC0C64 (ewram=0x02000C64) <- 0x12345678"));
}

#[test]
fn recent_work_ram_write_history_formats_hle_write_contexts() {
    let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

    recent_work_ram_write_history.record_hle_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0800_0000,
        GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0200,
            control: 0x0400_0001,
        },
        Arm7tdmiMemoryAccessWidth::Word,
        0x0200_0200,
        0x9796_9594,
    );

    let formatted_history = recent_work_ram_write_history.format_for_error();

    assert!(formatted_history.contains("Arm 0x08000000 HLE CpuSet:"));
    assert!(formatted_history.contains("store32 0x02000200"));
    assert!(formatted_history.contains("0x97969594"));
}

#[test]
fn recent_work_ram_write_history_formats_dma_write_contexts() {
    let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

    recent_work_ram_write_history.record_dma_write(
        0,
        emulation_gba_dma::GbaDmaChannelId::Dma2,
        0x0200_0100,
        Arm7tdmiMemoryAccessWidth::Word,
        0x0200_0200,
        0x1122_3344,
        3,
    );

    let formatted_history = recent_work_ram_write_history.format_for_error();

    assert!(formatted_history.contains("DMA Dma2 src 0x02000100:"));
    assert!(formatted_history.contains("store32 0x02000200 <- 0x11223344"));
}

#[test]
fn recent_work_ram_write_history_formats_machine_write_contexts() {
    let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

    recent_work_ram_write_history.record_machine_write(
        GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqScratchWordsClear,
        Arm7tdmiMemoryAccessWidth::Word,
        0x03FF_FFF8,
        0,
    );

    let formatted_history = recent_work_ram_write_history.format_for_error();

    assert!(formatted_history.contains("Machine no-BIOS IRQ scratch-word clear:"));
    assert!(formatted_history.contains("store32 0x03FFFFF8 (iwram=0x03007FF8) <- 0x00000000"));
}

#[test]
fn tracked_work_ram_write_history_retention_window_reports_evicted_entry_counts_and_sequence_bounds() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    for instruction_sequence_number in 0..=ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u64 {
        tracked_work_ram_write_history.record_write_with_instruction_snapshot(
            Some(instruction_sequence_number),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000u32.wrapping_add((instruction_sequence_number as u32).wrapping_mul(4)),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000u32.wrapping_add((instruction_sequence_number as u32).wrapping_mul(4)),
            0xABCD_0000u32.wrapping_add(instruction_sequence_number as u32),
        );
    }

    let retention_window = tracked_work_ram_write_history.retention_window();

    assert_eq!(retention_window.evicted_entry_count, 1);
    assert_eq!(retention_window.oldest_retained_instruction_sequence_number, Some(1));
    assert_eq!(
        retention_window.newest_retained_instruction_sequence_number,
        Some(ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u64)
    );
    assert_eq!(retention_window.unsequenced_retained_write_count, 0);
}

#[test]
fn recent_work_ram_write_history_ignores_non_ram_addresses() {
    let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

    recent_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_0010,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0400_0000,
        0x0000_BEEF,
    );

    assert_eq!(recent_work_ram_write_history.format_for_error(), "recent work RAM writes: none");
}

#[test]
fn tracked_work_ram_write_history_keeps_the_latest_write_for_each_canonical_address() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0000,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0200_0100,
        0x0000_1234,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0200_0002,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0200_0100,
        0x0000_5678,
    );

    let latest_write = tracked_work_ram_write_history
        .latest_write_for_canonical_address(0x0200_0100)
        .unwrap();

    assert_eq!(latest_write.execution_mode, emulation_arm_core::ArmExecutionMode::Thumb);
    assert_eq!(latest_write.instruction_address, 0x0200_0002);
    assert_eq!(latest_write.value, 0x0000_5678);
}

#[test]
fn tracked_work_ram_write_history_can_resolve_the_latest_write_before_a_later_load_sequence() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();
    let instruction_general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
    let instruction_general_register_value_sources = [None; ARM_GENERAL_REGISTER_COUNT];

    tracked_work_ram_write_history.record_write_with_instruction_snapshot(
        Some(10),
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_29A8,
        &instruction_general_register_values,
        &instruction_general_register_value_sources,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E2C,
        0x0000_1111,
    );
    tracked_work_ram_write_history.record_write_with_instruction_snapshot(
        Some(20),
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0801_6FCA,
        &instruction_general_register_values,
        &instruction_general_register_value_sources,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E2C,
        0x0000_2222,
    );

    let latest_write = tracked_work_ram_write_history
        .latest_write_for_canonical_address(0x0300_7E2C)
        .unwrap();
    let prior_write = tracked_work_ram_write_history
        .latest_write_for_canonical_address_before_instruction_sequence_number(0x0300_7E2C, 20)
        .unwrap();

    assert_eq!(latest_write.instruction_address, 0x0801_6FCA);
    assert_eq!(latest_write.value, 0x0000_2222);
    assert_eq!(prior_write.instruction_address, 0x0300_29A8);
    assert_eq!(prior_write.value, 0x0000_1111);
}

#[test]
fn tracked_work_ram_write_history_formats_recent_control_transfer_endpoints() {
    let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    recent_control_transfer_history.record_control_transfer(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0C5C,
        0x1AFF_0000,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x02FC_0C64,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BFC,
        Arm7tdmiMemoryAccessWidth::Word,
        0x0300_0C5C,
        0x1AFF_0000,
    );

    let formatted_history = tracked_work_ram_write_history.format_for_recent_control_transfer_addresses(&recent_control_transfer_history);

    assert!(formatted_history.contains("tracked work RAM writes for recent control transfer addresses:"));
    assert!(formatted_history.contains("source Arm 0x03000C5C: Arm 0x03000BFC: store32 0x03000C5C <- 0x1AFF0000"));
    assert!(formatted_history.contains("target Arm 0x02FC0C64 (ewram=0x02000C64): none"));
}

#[test]
fn tracked_work_ram_write_history_formats_hle_writes_for_recent_control_transfer_targets() {
    let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    recent_control_transfer_history.record_control_transfer(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0004,
        0xEA00_007D,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0200_0200,
    );
    tracked_work_ram_write_history.record_hle_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0800_0000,
        GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0200,
            control: 0x0400_0001,
        },
        Arm7tdmiMemoryAccessWidth::Word,
        0x0200_0200,
        0x9796_9594,
    );

    let formatted_history = tracked_work_ram_write_history.format_for_recent_control_transfer_addresses(&recent_control_transfer_history);

    assert!(formatted_history.contains("target Arm 0x02000200: Arm 0x08000000 HLE CpuSet: store32 0x02000200 <- 0x97969594"));
}

#[test]
fn tracked_work_ram_write_history_formats_watched_stack_addresses() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_245C,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7DCC,
        0x0000_7E1A,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0804,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E62,
        0x0000_02FC,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_1000,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E6A,
        0x0000_0300,
    );

    let formatted_history = tracked_work_ram_write_history.format_for_watched_stack_addresses();

    assert!(formatted_history.contains("tracked work RAM writes for watched stack addresses:"));
    assert!(formatted_history.contains("0x03007DCC: Arm 0x0300245C: store16 0x03007DCC <- 0x00007E1A"));
    assert!(formatted_history.contains("0x03007DCE: none"));
    assert!(formatted_history.contains("0x03007E0C: none"));
    assert!(formatted_history.contains("0x03007E0E: none"));
    assert!(formatted_history.contains("0x03007E24: none"));
    assert!(formatted_history.contains("0x03007E26: none"));
    assert!(formatted_history.contains("0x03007E28: none"));
    assert!(formatted_history.contains("0x03007E2A: none"));
    assert!(formatted_history.contains("0x03007E2C: none"));
    assert!(formatted_history.contains("0x03007E2E: none"));
    assert!(formatted_history.contains("0x03007E30: none"));
    assert!(formatted_history.contains("0x03007E32: none"));
    assert!(formatted_history.contains("0x03007E34: none"));
    assert!(formatted_history.contains("0x03007E36: none"));
    assert!(formatted_history.contains("0x03007E38: none"));
    assert!(formatted_history.contains("0x03007E3A: none"));
    assert!(formatted_history.contains("0x03007E3C: none"));
    assert!(formatted_history.contains("0x03007E3E: none"));
    assert!(formatted_history.contains("0x03007E40: none"));
    assert!(formatted_history.contains("0x03007E42: none"));
    assert!(formatted_history.contains("0x03007E44: none"));
    assert!(formatted_history.contains("0x03007E60: none"));
    assert!(formatted_history.contains("0x03007E62: Arm 0x03000804: store16 0x03007E62 <- 0x000002FC"));
    assert!(formatted_history.contains("0x03007E66: none"));
    assert!(formatted_history.contains("0x03007E6A: Thumb 0x08001000: store16 0x03007E6A <- 0x00000300"));
    assert!(formatted_history.contains("0x03007E6E: none"));
    assert!(formatted_history.contains("0x03007E72: none"));
}

#[test]
fn watched_stack_addresses_survive_tracked_history_eviction() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2A0C,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E2C,
        0x0000_0000,
    );
    for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + write_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000 + write_index * 4,
            0xABCD_0000 + write_index,
        );
    }

    let formatted_history = tracked_work_ram_write_history.format_for_watched_stack_addresses();

    assert!(formatted_history.contains("0x03007E2C: Arm 0x03002A0C: store16 0x03007E2C <- 0x00000000"));
}

#[test]
fn earlier_owner_rom_stack_frame_addresses_survive_tracked_history_eviction() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_29A8,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E24,
        0x0000_1234,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_29A8,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E42,
        0x0000_5678,
    );
    for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + write_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000 + write_index * 4,
            0xABCD_0000 + write_index,
        );
    }

    let formatted_history = tracked_work_ram_write_history.format_for_watched_stack_addresses();

    assert!(formatted_history.contains("0x03007E24: Arm 0x030029A8: store16 0x03007E24 <- 0x00001234"));
    assert!(formatted_history.contains("0x03007E42: Arm 0x030029A8: store16 0x03007E42 <- 0x00005678"));
}

#[test]
fn watched_stack_lookup_falls_back_after_tracked_history_eviction() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_29A8,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E2C,
        0x0000_0000,
    );
    for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + write_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000 + write_index * 4,
            0xABCD_0000 + write_index,
        );
    }

    let latest_write = tracked_work_ram_write_history
        .latest_write_for_canonical_address(0x0300_7E2C)
        .unwrap();

    assert_eq!(latest_write.instruction_address, 0x0300_29A8);
    assert_eq!(latest_write.bus_address, 0x0300_7E2C);
    assert_eq!(latest_write.value, 0x0000_0000);
}

#[test]
fn deeper_watched_stack_addresses_survive_tracked_history_eviction() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0801_6FCA,
        Arm7tdmiMemoryAccessWidth::Word,
        0x0300_7E30,
        0x0000_0000,
    );
    for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + write_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000 + write_index * 4,
            0xABCD_0000 + write_index,
        );
    }

    let latest_write = tracked_work_ram_write_history
        .latest_write_for_canonical_address(0x0300_7E30)
        .unwrap();

    assert_eq!(latest_write.instruction_address, 0x0801_6FCA);
    assert_eq!(latest_write.bus_address, 0x0300_7E30);
    assert_eq!(latest_write.value, 0x0000_0000);
}

#[test]
fn watched_stack_latest_writes_are_grouped_by_producer_instruction() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BBC,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E6A,
        0x0000_0000,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_0BBC,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E6E,
        0x0000_002E,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2570,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7E64,
        0x0000_7E70,
    );

    let grouped_writes = tracked_work_ram_write_history.watched_stack_latest_writes_grouped_by_instruction();

    assert_eq!(grouped_writes.len(), 2);
    assert_eq!(grouped_writes[0].0.instruction_address, 0x0300_2570);
    assert_eq!(grouped_writes[0].1, vec![0x0300_7E64]);
    assert_eq!(grouped_writes[1].0.instruction_address, 0x0300_0BBC);
    assert_eq!(grouped_writes[1].1, vec![0x0300_7E6A, 0x0300_7E6E]);
}

#[test]
fn current_stack_halfword_window_addresses_include_the_owner_rom_pointer_word_above_the_active_stack_pointer() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DD2))
        .unwrap();

    let current_stack_window_addresses = machine
        .arm7tdmi_current_stack_halfword_window_addresses()
        .unwrap();

    assert!(current_stack_window_addresses.contains(&0x0300_7DE4));
    assert!(current_stack_window_addresses.contains(&0x0300_7DE6));
}

#[test]
fn current_stack_halfword_window_writes_are_grouped_by_the_producer_instruction() {
    let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2680,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7DE4,
        0x0000_7DEE,
    );
    tracked_work_ram_write_history.record_write(
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2680,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0300_7DE6,
        0x0000_0300,
    );

    let grouped_writes = tracked_work_ram_write_history.latest_writes_grouped_by_instruction_for_canonical_addresses(&[0x0300_7DE4, 0x0300_7DE6]);

    assert_eq!(grouped_writes.len(), 1);
    assert_eq!(grouped_writes[0].0.instruction_address, 0x0300_2680);
    assert_eq!(grouped_writes[0].1, vec![0x0300_7DE4, 0x0300_7DE6]);
}

#[test]
fn current_stack_window_work_ram_write_format_includes_adjacent_halfword_slots() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DD2))
        .unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2680,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7DE4,
            0x0000_7DEE,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2680,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7DE6,
            0x0000_0300,
        );

    let formatted_history = machine.format_arm7tdmi_current_stack_window_work_ram_writes();

    assert!(formatted_history.contains("tracked work RAM writes for current stack window addresses:"));
    assert!(formatted_history.contains("0x03007DE4: Arm 0x03002680: store16 0x03007DE4 <- 0x00007DEE"));
    assert!(formatted_history.contains("0x03007DE6: Arm 0x03002680: store16 0x03007DE6 <- 0x00000300"));
}

#[test]
fn watched_stack_producer_write_provenance_reports_block_transfer_source_register_chains() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .store(0x0300_29A8, Arm7tdmiMemoryAccessWidth::Word, 0xE92D_D870)
        .unwrap();

    let mut source_execution_diagnostics = super::GbaMachineArm7tdmiExecutionDiagnostics::new();
    source_execution_diagnostics.record_register_changes(
        10,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2900,
        0xE1A0_6000,
        None,
        &[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[0; ARM_GENERAL_REGISTER_COUNT],
    );
    let register_value_sources = source_execution_diagnostics.latest_general_register_value_sources;
    let instruction_general_register_values = [
        0,
        0,
        0,
        0,
        0x0300_4B20,
        0xFFFE_E3A8,
        0,
        0,
        0,
        0,
        0,
        0x0000_5656,
        0x0300_7E42,
        0x0300_7E40,
        0x0801_9C51,
        0x0300_29B0,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(20),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_29A8,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E2C,
            0,
        );

    let formatted_provenance = machine.format_arm7tdmi_watched_stack_producer_write_provenances();

    assert!(formatted_provenance.contains("watched stack producer write provenance:"));
    assert!(formatted_provenance.contains("Arm 0x030029A8 producer for 0x03007E2C:"));
    assert!(formatted_provenance.contains("provenance: stmdb r13!, {r4-r6, r11-r12, r14-r15};"));
    assert!(formatted_provenance.contains("stored r6=0x00000000"));
}

#[test]
fn watched_stack_producer_write_provenance_expands_grouped_block_transfer_addresses() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .store(0x0300_29A8, Arm7tdmiMemoryAccessWidth::Word, 0xE92D_D870)
        .unwrap();

    let mut source_execution_diagnostics = super::GbaMachineArm7tdmiExecutionDiagnostics::new();
    source_execution_diagnostics.record_register_changes(
        10,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2900,
        0xE1A0_6000,
        None,
        &[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[0; ARM_GENERAL_REGISTER_COUNT],
    );
    source_execution_diagnostics.record_register_changes(
        11,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_28F8,
        0xE1A0_4000,
        None,
        &[0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[0; ARM_GENERAL_REGISTER_COUNT],
    );
    let register_value_sources = source_execution_diagnostics.latest_general_register_value_sources;
    let instruction_general_register_values = [
        0,
        0,
        0,
        0,
        0x0300_4B20,
        0xFFFE_E3A8,
        0,
        0,
        0,
        0,
        0,
        0x0000_5656,
        0x0300_7E42,
        0x0300_7E40,
        0x0801_9C51,
        0x0300_29B0,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(20),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_29A8,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E24,
            0x4B20,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(20),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_29A8,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E2C,
            0,
        );

    let formatted_provenance = machine.format_arm7tdmi_watched_stack_producer_write_provenances();

    assert!(formatted_provenance.contains("Arm 0x030029A8 producer for 0x03007E24, 0x03007E2C:"));
    assert!(formatted_provenance.contains("0x03007E24:"));
    assert!(formatted_provenance.contains("stored r4=0x03004B20"));
    assert!(formatted_provenance.contains("0x03007E2C:"));
    assert!(formatted_provenance.contains("stored r6=0x00000000"));
}

#[test]
fn current_stack_producer_write_provenance_reports_single_store_source_register_chains() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DD2))
        .unwrap();
    machine
        .memory_map
        .store(0x0300_2680, Arm7tdmiMemoryAccessWidth::Word, 0xE50B_2034)
        .unwrap();

    let mut source_execution_diagnostics = super::GbaMachineArm7tdmiExecutionDiagnostics::new();
    source_execution_diagnostics.record_register_changes(
        30,
        emulation_arm_core::ArmExecutionMode::Arm,
        0x0300_2674,
        0xE24B_202C,
        None,
        &[
            0,
            0,
            0x0300_7DE0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0,
            0x0300_7DD2,
            0,
            0x0300_267C,
        ],
        &[
            0,
            0,
            0x0300_7DEE,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E1A,
            0,
            0x0300_7DD2,
            0,
            0x0300_267C,
        ],
    );
    let register_value_sources = source_execution_diagnostics.latest_general_register_value_sources;
    let instruction_general_register_values = [
        0,
        0,
        0x0300_7DEE,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7E1A,
        0,
        0x0300_7DD2,
        0,
        0x0300_2688,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(31),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2680,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7DE6,
            0x0000_0300,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();
    println!("{formatted_provenance}");

    assert!(formatted_provenance.contains("current stack window producer write provenance:"));
    assert!(formatted_provenance.contains("Arm 0x03002680 producer for 0x03007DE6:"));
    assert!(formatted_provenance.contains("provenance: str r2, [r11, -#0x34];"));
    assert!(formatted_provenance.contains("stored r2=0x03007DEE"));
    assert!(formatted_provenance.contains("source register source: Arm 0x03002674: 0xE24B202C r2 0x03007DE0 -> 0x03007DEE"));
}

#[test]
fn current_stack_producer_write_provenance_decodes_thumb_immediate_store_source_chains() {
    const THUMB_SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0300_3D40;
    const THUMB_STORE_PROVENANCE_TEST_ADDRESS: u32 = 0x0300_3D44;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();
    machine
        .memory_map
        .store(THUMB_STORE_PROVENANCE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_6008)
        .unwrap();

    let mut source_execution_diagnostics = super::GbaMachineArm7tdmiExecutionDiagnostics::new();
    source_execution_diagnostics.record_register_changes(
        40,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_SOURCE_WRITE_TEST_ADDRESS,
        0x0000_1C08,
        None,
        &[
            0,
            0x0300_7DE4,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
        &[
            0x0678_0200,
            0x0300_7DE4,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
    );
    let register_value_sources = source_execution_diagnostics.latest_general_register_value_sources;
    let instruction_general_register_values = [
        0x0678_0200,
        0x0300_7DE4,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_STORE_PROVENANCE_TEST_ADDRESS + 2,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(41),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_STORE_PROVENANCE_TEST_ADDRESS,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0678_0200,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();
    println!("{formatted_provenance}");

    assert!(formatted_provenance.contains("Thumb 0x03003D44 producer for 0x03007DE4:"));
    assert!(formatted_provenance.contains("provenance: str r0, [r1, +#0x0];"));
    assert!(formatted_provenance.contains("stored r0=0x06780200"));
    assert!(formatted_provenance.contains("base register source: none"));
    assert!(formatted_provenance.contains("source register source: Thumb 0x03003D40: 0x1C08 r0 0x00000000 -> 0x06780200"));
}

#[test]
fn current_stack_producer_write_provenance_decodes_thumb_add_subtract_register_source_chains() {
    const THUMB_SOURCE_LEFT_REGISTER_WRITE_TEST_ADDRESS: u32 = 0x0300_3D30;
    const THUMB_SOURCE_RIGHT_REGISTER_WRITE_TEST_ADDRESS: u32 = 0x0300_3D32;
    const THUMB_SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0300_3D34;
    const THUMB_STORE_PROVENANCE_TEST_ADDRESS: u32 = 0x0300_3D36;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();
    machine
        .memory_map
        .store(THUMB_STORE_PROVENANCE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_6008)
        .unwrap();

    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        60,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_SOURCE_LEFT_REGISTER_WRITE_TEST_ADDRESS,
        0x0000_2220,
        None,
        &[0; ARM_GENERAL_REGISTER_COUNT],
        &[
            0,
            0,
            0x0000_0020,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_LEFT_REGISTER_WRITE_TEST_ADDRESS + 2,
        ],
    );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        61,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_SOURCE_RIGHT_REGISTER_WRITE_TEST_ADDRESS,
        0x0000_2308,
        None,
        &[
            0,
            0,
            0x0000_0020,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_RIGHT_REGISTER_WRITE_TEST_ADDRESS + 2,
        ],
        &[
            0,
            0,
            0x0000_0020,
            0x0000_0008,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_RIGHT_REGISTER_WRITE_TEST_ADDRESS + 2,
        ],
    );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        62,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_SOURCE_WRITE_TEST_ADDRESS,
        0x0000_18D0,
        None,
        &[
            0,
            0,
            0x0000_0020,
            0x0000_0008,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
        &[
            0x0000_0028,
            0,
            0x0000_0020,
            0x0000_0008,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
    );
    let register_value_sources = machine
        .arm7tdmi_execution_diagnostics
        .latest_general_register_value_sources;
    let instruction_general_register_values = [
        0x0000_0028,
        0x0300_7DE4,
        0x0000_0020,
        0x0000_0008,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_STORE_PROVENANCE_TEST_ADDRESS + 2,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(63),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_STORE_PROVENANCE_TEST_ADDRESS,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0000_0028,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert!(formatted_provenance.contains("Thumb 0x03003D36 producer for 0x03007DE4:"));
    assert!(formatted_provenance.contains("source register source: Thumb 0x03003D34: 0x18D0 r0 0x00000000 -> 0x00000028"));
    assert!(formatted_provenance.contains("provenance: add r0, r2, r3; pre r2=0x00000020, pre r3=0x00000008, result r0=0x00000028"));
    assert!(formatted_provenance.contains("source register source: Thumb 0x03003D30: 0x2220 r2 0x00000000 -> 0x00000020"));
    assert!(formatted_provenance.contains("second operand source: Thumb 0x03003D32: 0x2308 r3 0x00000000 -> 0x00000008"));
}

#[test]
fn current_stack_producer_write_provenance_decodes_thumb_load_store_source_chains() {
    const THUMB_IMMEDIATE_LOAD_TEST_ADDRESS: u32 = 0x0300_3D38;
    const THUMB_LITERAL_LOAD_TEST_ADDRESS: u32 = 0x0300_3D40;
    const THUMB_SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0300_3D42;
    const THUMB_STORE_PROVENANCE_TEST_ADDRESS: u32 = 0x0300_3D44;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();
    machine
        .memory_map
        .store(THUMB_IMMEDIATE_LOAD_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_681A)
        .unwrap();
    machine
        .memory_map
        .store(THUMB_LITERAL_LOAD_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_4B14)
        .unwrap();
    machine
        .memory_map
        .store(THUMB_SOURCE_WRITE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_18D0)
        .unwrap();
    machine
        .memory_map
        .store(THUMB_STORE_PROVENANCE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_6008)
        .unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(78),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS.wrapping_sub(4),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E20,
            0x0000_1111,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(79),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS.wrapping_sub(2),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E22,
            0x0000_0228,
        );

    let immediate_load_instruction_general_register_values = [
        0,
        0,
        0,
        0x0300_7E22,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_IMMEDIATE_LOAD_TEST_ADDRESS + 2,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            80,
            &immediate_load_instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7E22,
            0x0000_0228,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        80,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_IMMEDIATE_LOAD_TEST_ADDRESS,
        0x0000_681A,
        None,
        &immediate_load_instruction_general_register_values,
        &[
            0,
            0,
            0x0000_0228,
            0x0300_7E22,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS + 2,
        ],
    );

    let literal_load_instruction_general_register_values = [
        0,
        0,
        0x0000_0228,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_LITERAL_LOAD_TEST_ADDRESS + 4,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            81,
            &literal_load_instruction_general_register_values,
            &machine
                .arm7tdmi_execution_diagnostics
                .latest_general_register_value_sources,
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_LITERAL_LOAD_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            THUMB_LITERAL_LOAD_TEST_ADDRESS + 0x54,
            0x0200_0450,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        81,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_LITERAL_LOAD_TEST_ADDRESS,
        0x0000_4B14,
        None,
        &literal_load_instruction_general_register_values,
        &[
            0,
            0,
            0x0000_0228,
            0x0200_0450,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_LITERAL_LOAD_TEST_ADDRESS + 2,
        ],
    );

    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        82,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_SOURCE_WRITE_TEST_ADDRESS,
        0x0000_18D0,
        None,
        &[
            0,
            0x0300_7DE4,
            0x0000_0228,
            0x0200_0450,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
        &[
            0x0200_0678,
            0x0300_7DE4,
            0x0000_0228,
            0x0200_0450,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
    );
    let register_value_sources = machine
        .arm7tdmi_execution_diagnostics
        .latest_general_register_value_sources;
    let instruction_general_register_values = [
        0x0200_0678,
        0x0300_7DE4,
        0x0000_0228,
        0x0200_0450,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_STORE_PROVENANCE_TEST_ADDRESS + 2,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(83),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_STORE_PROVENANCE_TEST_ADDRESS,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0200_0678,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(84),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_STORE_PROVENANCE_TEST_ADDRESS.wrapping_add(2),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E20,
            0x0000_3333,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert!(formatted_provenance.contains("source register source: Thumb 0x03003D38: 0x681A r2 0x00000000 -> 0x00000228"));
    assert!(formatted_provenance.contains("source load: Thumb 0x03003D38: load32 0x03007E22 -> 0x00000228"));
    assert!(formatted_provenance.contains("provenance: ldr r2, [r3, +#0x0]; pre r3=0x03007E22, effective 0x03007E22, loaded r2=0x00000228"));
    assert!(formatted_provenance.contains("retained source-region writes for 0x03007E20..0x03007E23:"));
    assert!(formatted_provenance.contains("before load:"));
    assert!(formatted_provenance.contains("Thumb 0x03003D34: store16 0x03007E20 <- 0x00001111"));
    assert!(formatted_provenance.contains("Thumb 0x03003D36: store16 0x03007E22 <- 0x00000228"));
    assert!(formatted_provenance.contains("after load:"));
    assert!(formatted_provenance.contains("Thumb 0x03003D46: store16 0x03007E20 <- 0x00003333"));
    assert!(formatted_provenance.contains("second operand source: Thumb 0x03003D40: 0x4B14 r3 0x00000000 -> 0x02000450"));
    assert!(formatted_provenance.contains("source load: Thumb 0x03003D40: load32 0x03003D94 -> 0x02000450"));
    assert!(
        formatted_provenance
            .contains("provenance: ldr r3, [r15, +#0x50]; pre r15=0x03003D44, aligned base=0x03003D44, effective 0x03003D94, loaded r3=0x02000450")
    );
}

#[test]
fn current_stack_producer_write_provenance_notes_retained_history_eviction_when_source_region_writes_fall_out() {
    const THUMB_IMMEDIATE_LOAD_TEST_ADDRESS: u32 = 0x0300_3D38;
    const THUMB_LITERAL_LOAD_TEST_ADDRESS: u32 = 0x0300_3D40;
    const THUMB_SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0300_3D42;
    const THUMB_STORE_PROVENANCE_TEST_ADDRESS: u32 = 0x0300_3D44;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();
    machine
        .memory_map
        .store(THUMB_IMMEDIATE_LOAD_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_681A)
        .unwrap();
    machine
        .memory_map
        .store(THUMB_LITERAL_LOAD_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_4B14)
        .unwrap();
    machine
        .memory_map
        .store(THUMB_SOURCE_WRITE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_18D0)
        .unwrap();
    machine
        .memory_map
        .store(THUMB_STORE_PROVENANCE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_6008)
        .unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(78),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS.wrapping_sub(4),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E20,
            0x0000_1111,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(79),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS.wrapping_sub(2),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E22,
            0x0000_0228,
        );

    let immediate_load_instruction_general_register_values = [
        0,
        0,
        0,
        0x0300_7E22,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_IMMEDIATE_LOAD_TEST_ADDRESS + 2,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            80,
            &immediate_load_instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7E22,
            0x0000_0228,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        80,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_IMMEDIATE_LOAD_TEST_ADDRESS,
        0x0000_681A,
        None,
        &immediate_load_instruction_general_register_values,
        &[
            0,
            0,
            0x0000_0228,
            0x0300_7E22,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_IMMEDIATE_LOAD_TEST_ADDRESS + 2,
        ],
    );

    let literal_load_instruction_general_register_values = [
        0,
        0,
        0x0000_0228,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_LITERAL_LOAD_TEST_ADDRESS + 4,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            81,
            &literal_load_instruction_general_register_values,
            &machine
                .arm7tdmi_execution_diagnostics
                .latest_general_register_value_sources,
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_LITERAL_LOAD_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            THUMB_LITERAL_LOAD_TEST_ADDRESS + 0x54,
            0x0200_0450,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        81,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_LITERAL_LOAD_TEST_ADDRESS,
        0x0000_4B14,
        None,
        &literal_load_instruction_general_register_values,
        &[
            0,
            0,
            0x0000_0228,
            0x0200_0450,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_LITERAL_LOAD_TEST_ADDRESS + 2,
        ],
    );

    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        82,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_SOURCE_WRITE_TEST_ADDRESS,
        0x0000_18D0,
        None,
        &[
            0,
            0x0300_7DE4,
            0x0000_0228,
            0x0200_0450,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
        &[
            0x0200_0678,
            0x0300_7DE4,
            0x0000_0228,
            0x0200_0450,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DE4,
            0,
            THUMB_SOURCE_WRITE_TEST_ADDRESS + 2,
        ],
    );
    let register_value_sources = machine
        .arm7tdmi_execution_diagnostics
        .latest_general_register_value_sources;
    let instruction_general_register_values = [
        0x0200_0678,
        0x0300_7DE4,
        0x0000_0228,
        0x0200_0450,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DE4,
        0,
        THUMB_STORE_PROVENANCE_TEST_ADDRESS + 2,
    ];

    for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u64 {
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .record_write_with_instruction_snapshot(
                Some(100 + write_index),
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000u32.wrapping_add((write_index as u32).wrapping_mul(4)),
                &[0; ARM_GENERAL_REGISTER_COUNT],
                &[None; ARM_GENERAL_REGISTER_COUNT],
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_1000u32.wrapping_add((write_index as u32).wrapping_mul(4)),
                0xABCD_0000u32.wrapping_add(write_index as u32),
            );
    }

    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(4_500),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_STORE_PROVENANCE_TEST_ADDRESS,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0200_0678,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(4_501),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_STORE_PROVENANCE_TEST_ADDRESS.wrapping_add(2),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E20,
            0x0000_3333,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert!(formatted_provenance.contains("source load: Thumb 0x03003D38: load32 0x03007E22 -> 0x00000228"));
    assert!(formatted_provenance.contains("retained source-region writes for 0x03007E20..0x03007E23:"));
    assert!(formatted_provenance.contains("before load: none"));
    assert!(formatted_provenance.contains("after load:"));
    assert!(formatted_provenance.contains("Thumb 0x03003D46: store16 0x03007E20 <- 0x00003333"));
    assert!(formatted_provenance.contains(
        "retention note: tracked work-RAM write history evicted 4 older entries; the retained sequenced window starts at 102 and ends at 4501 while this load is sequence 80, so any earlier source-region write would already be outside retained history."
    ));
}

#[test]
fn current_stack_producer_write_provenance_preserves_watched_source_region_writes_across_general_history_eviction() {
    const SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0200_0114;
    const LATER_SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0200_0118;
    const SOURCE_LOAD_TEST_ADDRESS: u32 = 0x0300_2674;
    const STACK_STORE_TEST_ADDRESS: u32 = 0x0300_2680;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();
    machine
        .memory_map
        .store(SOURCE_WRITE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE580_2000)
        .unwrap();
    machine
        .memory_map
        .store(LATER_SOURCE_WRITE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE580_2000)
        .unwrap();
    machine
        .memory_map
        .store(SOURCE_LOAD_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE593_2000)
        .unwrap();
    machine
        .memory_map
        .store(STACK_STORE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE50B_2034)
        .unwrap();

    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(78),
            emulation_arm_core::ArmExecutionMode::Arm,
            SOURCE_WRITE_TEST_ADDRESS,
            &[
                0x0200_08A0,
                0,
                0x0000_0228,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                SOURCE_WRITE_TEST_ADDRESS + 8,
            ],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_08A0,
            0x0000_0228,
        );

    let source_load_instruction_general_register_values = [
        0,
        0,
        0,
        0x0200_08A0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7E18,
        0,
        0x0300_7DE4,
        0,
        SOURCE_LOAD_TEST_ADDRESS + 8,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_data_load_history
        .record_load(
            80,
            &source_load_instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            SOURCE_LOAD_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_08A0,
            0x0000_0228,
        );
    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        80,
        emulation_arm_core::ArmExecutionMode::Arm,
        SOURCE_LOAD_TEST_ADDRESS,
        0xE593_2000,
        None,
        &source_load_instruction_general_register_values,
        &[
            0,
            0,
            0x0000_0228,
            0x0200_08A0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7E18,
            0,
            0x0300_7DE4,
            0,
            SOURCE_LOAD_TEST_ADDRESS + 8,
        ],
    );

    for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u64 {
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .record_write_with_instruction_snapshot(
                Some(100 + write_index),
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_1000u32.wrapping_add((write_index as u32).wrapping_mul(4)),
                &[0; ARM_GENERAL_REGISTER_COUNT],
                &[None; ARM_GENERAL_REGISTER_COUNT],
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_2000u32.wrapping_add((write_index as u32).wrapping_mul(4)),
                0xABCD_0000u32.wrapping_add(write_index as u32),
            );
    }

    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(4_500),
            emulation_arm_core::ArmExecutionMode::Arm,
            LATER_SOURCE_WRITE_TEST_ADDRESS,
            &[
                0x0200_08A0,
                0,
                0x0000_033C,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0x0300_7DE4,
                0,
                LATER_SOURCE_WRITE_TEST_ADDRESS + 8,
            ],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_08A0,
            0x0000_033C,
        );

    let register_value_sources = machine
        .arm7tdmi_execution_diagnostics
        .latest_general_register_value_sources;
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(4_501),
            emulation_arm_core::ArmExecutionMode::Arm,
            STACK_STORE_TEST_ADDRESS,
            &[
                0,
                0,
                0x0000_0228,
                0x0200_08A0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0x0300_7E18,
                0,
                0x0300_7DE4,
                0,
                STACK_STORE_TEST_ADDRESS + 8,
            ],
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0000_0228,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert!(formatted_provenance.contains("source load: Arm 0x03002674: load32 0x020008A0 -> 0x00000228"));
    assert!(formatted_provenance.contains("source write: Arm 0x02000114: store32 0x020008A0 <- 0x00000228"));
    assert!(!formatted_provenance.contains("source write: none before load; latest retained write is later:"));
    assert!(formatted_provenance.contains("retained source-region writes for 0x020008A0..0x020008A3:"));
    assert!(formatted_provenance.contains("before load:"));
    assert!(formatted_provenance.contains("Arm 0x02000114: store32 0x020008A0 <- 0x00000228"));
    assert!(formatted_provenance.contains("after load:"));
    assert!(formatted_provenance.contains("Arm 0x02000118: store32 0x020008A0 <- 0x0000033C"));
    assert!(!formatted_provenance.contains("before load: none"));
}

#[test]
fn current_stack_producer_write_provenance_decodes_thumb_address_operation_base_sources() {
    const THUMB_BASE_WRITE_TEST_ADDRESS: u32 = 0x0300_3D50;
    const THUMB_STORE_PROVENANCE_TEST_ADDRESS: u32 = 0x0300_3D52;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();
    machine
        .memory_map
        .store(THUMB_STORE_PROVENANCE_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_6008)
        .unwrap();

    machine.arm7tdmi_execution_diagnostics.record_register_changes(
        70,
        emulation_arm_core::ArmExecutionMode::Thumb,
        THUMB_BASE_WRITE_TEST_ADDRESS,
        0x0000_A902,
        None,
        &[
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DDC,
            0,
            THUMB_BASE_WRITE_TEST_ADDRESS + 2,
        ],
        &[
            0,
            0x0300_7DE4,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x0300_7DDC,
            0,
            THUMB_BASE_WRITE_TEST_ADDRESS + 2,
        ],
    );
    let register_value_sources = machine
        .arm7tdmi_execution_diagnostics
        .latest_general_register_value_sources;
    let instruction_general_register_values = [
        0x0000_0012,
        0x0300_7DE4,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0x0300_7DDC,
        0,
        THUMB_STORE_PROVENANCE_TEST_ADDRESS + 2,
    ];
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write_with_instruction_snapshot(
            Some(71),
            emulation_arm_core::ArmExecutionMode::Thumb,
            THUMB_STORE_PROVENANCE_TEST_ADDRESS,
            &instruction_general_register_values,
            &register_value_sources,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0000_0012,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert!(formatted_provenance.contains("Thumb 0x03003D52 producer for 0x03007DE4:"));
    assert!(formatted_provenance.contains("base register source: Thumb 0x03003D50: 0xA902 r1 0x00000000 -> 0x03007DE4"));
    assert!(formatted_provenance.contains("provenance: add r1, r13, #0x8; pre r13=0x03007DDC, result r1=0x03007DE4"));
    assert!(formatted_provenance.contains("base register source: none"));
}

#[test]
fn current_stack_producer_write_provenance_formats_dma_writes() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();

    machine
        .arm7tdmi_execution_diagnostics
        .record_dma_work_ram_write(
            emulation_gba_dma::GbaDmaChannelId::Dma0,
            0x0200_0100,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x1122_3344,
            0,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert!(formatted_provenance.contains("Arm 0x02000100 producer for 0x03007DE4:"));
    assert!(formatted_provenance.contains("provenance: DMA Dma0 transferred 0x11223344 from 0x02000100 to 0x03007DE4; remaining units after transfer=0"));
}

#[test]
fn current_stack_producer_write_provenance_formats_machine_writes() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DE4))
        .unwrap();

    machine
        .arm7tdmi_execution_diagnostics
        .record_machine_work_ram_write(
            GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqAcknowledgeFlagsUpdate,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7DE4,
            0x0000_0001,
        );

    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert!(formatted_provenance.contains("Machine no-BIOS IRQ acknowledge flags update producer for 0x03007DE4:"));
    assert!(formatted_provenance.contains("provenance: machine-owned no-BIOS IRQ acknowledge-flags helper wrote 0x00000001 to 0x03007DE4"));
}

#[test]
fn register_snapshot_reports_missing_saved_program_status_registers_as_unavailable() {
    let mut register_file = ArmRegisterFile::default();
    register_file
        .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        .unwrap();

    let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

    assert!(formatted_register_snapshot.contains("r15=0x08000008"));
    assert!(formatted_register_snapshot.contains("cpsr=0x0000001F"));
    assert!(formatted_register_snapshot.contains("spsr=unavailable"));
}

#[test]
fn register_snapshot_reports_saved_program_status_registers_when_the_current_mode_has_one() {
    let mut register_file = ArmRegisterFile::default();
    let mut irq_program_status_register = ArmProgramStatusRegister::from_bits(0);
    irq_program_status_register.set_privilege_mode(emulation_arm_core::ArmPrivilegeMode::Irq);
    register_file.apply_cpsr(irq_program_status_register).unwrap();
    register_file
        .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0xA000_001F))
        .unwrap();

    let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

    assert!(formatted_register_snapshot.contains("cpsr=0x00000012"));
    assert!(formatted_register_snapshot.contains("spsr=0xA000001F"));
}
