use super::*;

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
fn current_stack_base_register_value_sources_retain_source_writes_after_work_ram_history_eviction() {
    const SOURCE_WRITE_TEST_ADDRESS: u32 = 0x0200_0100;
    const LOAD_TEST_ADDRESS: u32 = 0x0300_0100;
    const STACK_BASE_SOURCE_ADDRESS: u32 = 0x0300_7E20;
    const LOADED_STACK_BASE_VALUE: u32 = 0x0300_7E1A;

    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(11, LOADED_STACK_BASE_VALUE)?;
            register_file.write_register(13, 0x0300_7DD2)
        })
        .unwrap();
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
        0x0300_7DD2,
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
            0x0300_7DD2,
            0,
            LOAD_TEST_ADDRESS + 8,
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

    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_write_for_canonical_address(STACK_BASE_SOURCE_ADDRESS)
            .is_none()
    );

    let formatted_sources = machine.format_arm7tdmi_current_stack_base_register_value_sources();

    assert!(formatted_sources.contains("r11=0x03007E1A"));
    assert!(formatted_sources.contains("source load: Arm 0x03000100: load32 0x03007E20 -> 0x03007E1A"));
    assert!(formatted_sources.contains("source write: Arm 0x02000100: store32 0x03007E20 <- 0x03007E1A"));
    assert!(formatted_sources.contains("retained source-region writes for 0x03007E20..0x03007E23:"));
    assert!(formatted_sources.contains("before load:"));
    assert!(formatted_sources.contains("Arm 0x02000100: store32 0x03007E20 <- 0x03007E1A"));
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
