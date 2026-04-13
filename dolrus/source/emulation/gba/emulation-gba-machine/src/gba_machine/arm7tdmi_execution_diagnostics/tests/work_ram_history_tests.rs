use super::*;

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
