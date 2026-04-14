use super::*;

fn enable_shared_callback_surface_tracking(machine: &mut GbaMachine) {
    machine
        .arm7tdmi_execution_diagnostics
        .shared_callback_surface_tracking_enabled = true;
}

#[test]
fn current_stack_halfword_window_addresses_cover_every_halfword_in_the_surrounding_aligned_word_window() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, 0x0300_7DD2))
        .unwrap();

    let current_stack_window_addresses = machine
        .arm7tdmi_current_stack_halfword_window_addresses()
        .unwrap();

    assert_eq!(
        current_stack_window_addresses,
        vec![
            0x0300_7DBC,
            0x0300_7DBE,
            0x0300_7DC0,
            0x0300_7DC2,
            0x0300_7DC4,
            0x0300_7DC6,
            0x0300_7DC8,
            0x0300_7DCA,
            0x0300_7DCC,
            0x0300_7DCE,
            0x0300_7DD0,
            0x0300_7DD2,
            0x0300_7DD4,
            0x0300_7DD6,
            0x0300_7DD8,
            0x0300_7DDA,
            0x0300_7DDC,
            0x0300_7DDE,
            0x0300_7DE0,
            0x0300_7DE2,
            0x0300_7DE4,
            0x0300_7DE6,
        ]
    );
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
fn shared_callback_surface_work_ram_write_format_reports_tracked_runtime_slots() {
    let mut machine = GbaMachine::new().unwrap();
    enable_shared_callback_surface_tracking(&mut machine);
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0708,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C6C,
            0x0200_3F00,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_07BC,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C78,
            0x0801_7E25,
        );

    let formatted_history = machine.format_arm7tdmi_shared_callback_surface_work_ram_writes();

    assert!(formatted_history.contains("tracked work RAM writes for shared callback surface addresses:"));
    assert!(formatted_history.contains("0x03000C6C: Arm 0x08000708: store32 0x03000C6C <- 0x02003F00"));
    assert!(formatted_history.contains("0x03000C78: Arm 0x080007BC: store32 0x03000C78 <- 0x08017E25"));
}

#[test]
fn shared_callback_surface_producer_instruction_windows_group_related_runtime_slots() {
    const CALLBACK_SURFACE_PRODUCER_TEST_ADDRESS: u32 = 0x0300_0708;

    let mut machine = GbaMachine::new().unwrap();
    enable_shared_callback_surface_tracking(&mut machine);
    machine
        .memory_map
        .store(CALLBACK_SURFACE_PRODUCER_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE58F_C000)
        .unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_PRODUCER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C6C,
            0x0200_3F00,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_PRODUCER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C70,
            0x0300_7E20,
        );

    let formatted_windows = machine.format_arm7tdmi_shared_callback_surface_producer_instruction_windows();

    assert!(formatted_windows.contains("shared callback surface producer instruction windows:"));
    assert!(formatted_windows.contains("Arm 0x03000708 producer for 0x03000C6C, 0x03000C70"));
    assert!(formatted_windows.contains("=> 0x03000708: 0xE58FC000"));
}

#[test]
fn shared_callback_surface_consumer_instruction_windows_group_related_runtime_slots() {
    const CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS: u32 = 0x0300_07E4;

    let mut machine = GbaMachine::new().unwrap();
    enable_shared_callback_surface_tracking(&mut machine);
    machine
        .memory_map
        .store(CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS - 4, Arm7tdmiMemoryAccessWidth::Word, 0xE59F_3000)
        .unwrap();
    machine
        .memory_map
        .store(CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE590_2000)
        .unwrap();
    machine
        .memory_map
        .store(CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS + 4, Arm7tdmiMemoryAccessWidth::Word, 0xE282_2001)
        .unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_data_load_history
        .record_load(
            17,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C70,
            0x0802_0200,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_data_load_history
        .record_load(
            17,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C74,
            0x0000_001C,
        );

    let formatted_windows = machine.format_arm7tdmi_shared_callback_surface_consumer_instruction_windows();

    assert!(formatted_windows.contains("shared callback surface consumer instruction windows:"));
    assert!(formatted_windows.contains("Arm 0x030007E4 consumer for 0x03000C70, 0x03000C74"));
    assert!(formatted_windows.contains("=> 0x030007E4: 0xE5902000"));
}

#[test]
fn shared_callback_surface_consumer_load_provenance_groups_related_runtime_slots() {
    const CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS: u32 = 0x0300_07E4;

    let mut machine = GbaMachine::new().unwrap();
    enable_shared_callback_surface_tracking(&mut machine);
    let mut instruction_general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
    instruction_general_register_values[0] = 0x0300_0C70;
    machine
        .memory_map
        .store(CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE8B0_000C)
        .unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_data_load_history
        .record_load(
            17,
            &instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C70,
            0x0802_0200,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_data_load_history
        .record_load(
            17,
            &instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C74,
            0x0000_001C,
        );

    let formatted_provenance = machine.format_arm7tdmi_shared_callback_surface_consumer_load_provenances();

    assert!(formatted_provenance.contains("shared callback surface consumer load provenance:"));
    assert!(formatted_provenance.contains("Arm 0x030007E4 consumer for 0x03000C70, 0x03000C74:"));
    assert!(formatted_provenance.contains("0x03000C70:"));
    assert!(formatted_provenance.contains("loaded r2=0x08020200"));
    assert!(formatted_provenance.contains("0x03000C74:"));
    assert!(formatted_provenance.contains("loaded r3=0x0000001C"));
}

#[test]
fn shared_callback_surface_consumer_source_writes_retain_callback_history_after_general_write_eviction() {
    const CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS: u32 = 0x0300_07E4;

    let mut machine = GbaMachine::new().unwrap();
    enable_shared_callback_surface_tracking(&mut machine);
    let mut instruction_general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
    instruction_general_register_values[0] = 0x0300_0C70;
    machine
        .memory_map
        .store(CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xE8B0_000C)
        .unwrap();
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0768,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C70,
            0x0802_0200,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0768,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C70,
            0x0802_0200,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_076C,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C74,
            0x0000_001C,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_076C,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C74,
            0x0000_001C,
        );

    for write_index in 0..(super::ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT + 8) {
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .record_write(
                emulation_arm_core::ArmExecutionMode::Thumb,
                0x081D_A7E2,
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0300_2000 + (write_index as u32 * 2),
                write_index as u32,
            );
    }

    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_0C70)
            .is_none()
    );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_data_load_history
        .record_load(
            17,
            &instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C70,
            0x0802_0200,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_data_load_history
        .record_load(
            17,
            &instruction_general_register_values,
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            CALLBACK_SURFACE_CONSUMER_TEST_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C74,
            0x0000_001C,
        );

    let formatted_source_writes = machine.format_arm7tdmi_shared_callback_surface_consumer_source_writes();

    assert!(formatted_source_writes.contains("shared callback surface consumer source writes:"));
    assert!(formatted_source_writes.contains("Arm 0x030007E4 consumer for 0x03000C70, 0x03000C74:"));
    assert!(formatted_source_writes.contains("0x03000C70:"));
    assert!(formatted_source_writes.contains("store32 0x03000C70 <- 0x08020200"));
    assert!(formatted_source_writes.contains("0x03000C74:"));
    assert!(formatted_source_writes.contains("store32 0x03000C74 <- 0x0000001C"));
}

#[test]
fn shared_callback_surface_formatting_retains_older_slots_after_general_work_ram_history_eviction() {
    let mut machine = GbaMachine::new().unwrap();
    enable_shared_callback_surface_tracking(&mut machine);
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0768,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C74,
            0x0300_7CBC,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0768,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C74,
            0x0300_7CBC,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_07BC,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C78,
            0x0800_063C,
        );
    machine
        .arm7tdmi_execution_diagnostics
        .tracked_shared_callback_surface_work_ram_write_history
        .record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_07BC,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C78,
            0x0800_063C,
        );

    for write_index in 0..(super::ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT + 8) {
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .record_write(
                emulation_arm_core::ArmExecutionMode::Thumb,
                0x081D_A7E2,
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0300_2000 + (write_index as u32 * 2),
                write_index as u32,
            );
    }

    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_0C74)
            .is_none()
    );
    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_0C78)
            .is_none()
    );

    let formatted_history = machine.format_arm7tdmi_shared_callback_surface_work_ram_writes();

    assert!(formatted_history.contains("0x03000C74: Arm 0x08000768: store32 0x03000C74 <- 0x03007CBC"));
    assert!(formatted_history.contains("0x03000C78: Arm 0x080007BC: store32 0x03000C78 <- 0x0800063C"));
}

#[test]
fn bios_space_shared_callback_surface_writes_do_not_enable_runtime_callback_surface_tracking() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
    machine
        .arm7tdmi_execution_diagnostics
        .begin_instruction(&instruction_general_register_values);
    {
        let mut memory_view = machine.arm7tdmi_execution_diagnostics.memory_view();
        memory_view.record_work_ram_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0000_0100,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C6C,
            0xAAAA_AAAA,
        );
    }
    machine.arm7tdmi_execution_diagnostics.finish_instruction();

    assert!(
        !machine
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
    );
    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_0C6C)
            .is_some()
    );
    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_0C6C)
            .is_none()
    );
    assert!(
        machine
            .format_arm7tdmi_shared_callback_surface_work_ram_writes()
            .is_empty()
    );
    assert!(
        machine
            .format_arm7tdmi_shared_callback_surface_current_values()
            .is_empty()
    );
}

#[test]
fn game_pak_shared_callback_surface_writes_enable_runtime_callback_surface_tracking() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
    machine
        .arm7tdmi_execution_diagnostics
        .begin_instruction(&instruction_general_register_values);
    {
        let mut memory_view = machine.arm7tdmi_execution_diagnostics.memory_view();
        memory_view.record_work_ram_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0768,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C70,
            0x0802_0200,
        );
    }
    machine.arm7tdmi_execution_diagnostics.finish_instruction();

    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
    );
    assert!(
        machine
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_0C70)
            .is_some()
    );

    let formatted_history = machine.format_arm7tdmi_shared_callback_surface_work_ram_writes();
    assert!(formatted_history.contains("tracked work RAM writes for shared callback surface addresses:"));
    assert!(formatted_history.contains("0x03000C70: Arm 0x08000768: store32 0x03000C70 <- 0x08020200"));
}
