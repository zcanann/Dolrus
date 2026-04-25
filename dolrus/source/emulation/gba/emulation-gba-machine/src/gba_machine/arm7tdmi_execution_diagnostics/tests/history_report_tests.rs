use super::*;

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
fn recent_hle_software_interrupt_snapshot_includes_argument_summaries() {
    let mut recent_hle_software_interrupt_history = GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new();

    recent_hle_software_interrupt_history.record_software_interrupt(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_0010,
        GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: 0x0800_4000,
            destination_address: 0x0200_0100,
            control: 0x0400_0002,
        },
    );

    let snapshot_state = recent_hle_software_interrupt_history.snapshot_state();

    assert_eq!(snapshot_state.entries().len(), 1);
    assert_eq!(
        snapshot_state.entries()[0],
        GbaMachineRecentHleSoftwareInterruptEntry::new(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_0010,
            1,
            "CpuSet(src=0x08004000,dst=0x02000100,ctrl=0x04000002)",
        ),
    );
}

#[test]
fn recent_program_status_register_history_keeps_only_the_most_recent_entries() {
    let mut recent_program_status_register_history = GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new();

    let retained_entry_count = ARM7TDMI_RECENT_PROGRAM_STATUS_REGISTER_HISTORY_LIMIT as u32;
    for instruction_index in 0..retained_entry_count + 2 {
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
    assert!(formatted_history.contains(&format!("cpsr 0x0000001F -> 0x{:08X}", 0x4000_001F + retained_entry_count + 1)));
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
fn recent_data_store_history_keeps_only_the_most_recent_entries() {
    let mut recent_data_store_history = GbaMachineArm7tdmiRecentDataStoreHistory::new();

    for instruction_index in 0..18u32 {
        recent_data_store_history.record_store(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000 + instruction_index * 4,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_1000 + instruction_index * 4,
            0xA0A0_0000 + instruction_index,
        );
    }

    let formatted_history = recent_data_store_history.format_for_error();

    assert!(!formatted_history.contains("0x02000000: store32 0x02001000"));
    assert!(!formatted_history.contains("0x02000004: store32 0x02001004"));
    assert!(formatted_history.contains("0x02000008: store32 0x02001008"));
    assert!(formatted_history.contains("0x02000044: store32 0x02001044"));
}

#[test]
fn recent_data_store_history_formats_known_io_register_names() {
    let mut recent_data_store_history = GbaMachineArm7tdmiRecentDataStoreHistory::new();

    recent_data_store_history.record_store(
        emulation_arm_core::ArmExecutionMode::Thumb,
        0x0800_1234,
        Arm7tdmiMemoryAccessWidth::Halfword,
        0x0400_0000,
        0x0000_0080,
    );

    let formatted_history = recent_data_store_history.format_for_error();

    assert!(formatted_history.contains("Thumb 0x08001234: store16 0x04000000(DISPCNT) <- 0x00000080"));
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
