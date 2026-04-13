use super::*;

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
