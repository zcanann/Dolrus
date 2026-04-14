use crate::{WiiMachine, WiiMachineApploaderBootstrapState, WiiMachineApploaderTransferRequest};
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_wii_load_report, build_wii_load_report_with_apploader_bootstrap_state,
    seed_apploader_transfer_request, standard_main_loop_apploader_bootstrap_state, transition_machine_to_main_dol_ready,
};

#[test]
fn rejects_completing_an_apploader_main_call_result_outside_the_main_phase() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let complete_error = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        complete_error.message(),
        "wii machine can only complete an apploader main call from the main phase but the current phase is entry"
    );
}

#[test]
fn rejects_booting_the_main_dol_from_a_non_entry_phase() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();

    let boot_error = machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        boot_error.message(),
        "wii machine can only boot the main DOL from the entry phase but the current phase is init"
    );
}

#[test]
fn rejects_completing_an_apploader_close_call_result_outside_the_close_phase() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let complete_error = machine.complete_apploader_close_call().unwrap_err();

    assert_eq!(
        complete_error.message(),
        "wii machine can only complete an apploader close call from the close phase but the current phase is entry"
    );
}

#[test]
fn booting_the_main_dol_executes_the_init_callback_guard() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    machine.write_main_ram_u32(0x8120_0040, 0x4800_0000).unwrap();

    let boot_error = machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        boot_error.message(),
        "wii machine apploader init callback did not return to 0x00000000 within 256 executed instruction(s)"
    );
}

#[test]
fn rejects_advancing_apploader_main_toward_close_before_the_entry_callback_populates_the_close_address() {
    let load_report = build_wii_load_report_with_apploader_bootstrap_state(WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0, 0, 0, 0));
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    let close_error = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        close_error.message(),
        "wii machine cannot advance from the apploader main loop toward close before the entry callback populates the close function address"
    );
}

#[test]
fn rejects_apploader_transfer_requests_that_extend_past_the_partition_image() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    seed_apploader_transfer_request(&mut machine, WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x20, 0xFFFC));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "wii partition data image byte range 262128..262160 exceeds the logical partition data size 262144"
    );
}

#[test]
fn rejects_executing_an_apploader_callback_after_the_main_dol_is_ready() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let execution_error = machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        execution_error.message(),
        "wii machine can only execute an apploader callback from the entry, init, main, or close phases but the current phase is main-dol-ready"
    );
}

#[test]
fn rejects_executing_an_apploader_callback_when_it_does_not_return_before_the_guard_budget() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8120_0000, 0x4800_0000).unwrap();

    let execution_error = machine
        .execute_current_apploader_callback_from_main_ram_until_return(4)
        .unwrap_err();

    assert_eq!(
        execution_error.message(),
        "wii machine apploader entry callback did not return to 0x00000000 within 4 executed instruction(s)"
    );
}

#[test]
fn rejects_reading_a_typed_fst_layout_after_low_memory_words_drift_out_of_sync() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_0034, 0x817F_EC60).unwrap();

    let layout_error = machine.read_bootstrap_file_system_table_layout().unwrap_err();

    assert_eq!(
        layout_error.message(),
        "wii machine low-memory arena high word at 0x80000034 has 0x817FEC60 but the FST start word at 0x80000038 has 0x817FF700"
    );
}

#[test]
fn rejects_reading_a_typed_fst_layout_after_the_low_memory_start_drifts_to_a_noncanonical_but_matching_value() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_0034, 0x817F_F6E0).unwrap();
    machine.write_main_ram_u32(0x8000_0038, 0x817F_F6E0).unwrap();

    let layout_error = machine.read_bootstrap_file_system_table_layout().unwrap_err();

    assert_eq!(
        layout_error.message(),
        "wii machine low-memory FST start word at 0x80000038 has 0x817FF6E0 but the canonical start for maximum size 0x00000900 is 0x817FF700"
    );
}

#[test]
fn rejects_reading_a_typed_fst_layout_after_low_memory_words_drift_to_another_canonical_layout() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_0034, 0x817F_F6E0).unwrap();
    machine.write_main_ram_u32(0x8000_0038, 0x817F_F6E0).unwrap();
    machine.write_main_ram_u32(0x8000_003C, 0x0000_0920).unwrap();

    let layout_error = machine.read_bootstrap_file_system_table_layout().unwrap_err();

    assert_eq!(
        layout_error.message(),
        "wii machine low-memory FST handoff words at 0x80000038/0x8000003C describe start 0x817FF6E0 and maximum size 0x00000920 but the retained typed layout expects start 0x817FF700 and maximum size 0x00000900"
    );
}

#[test]
fn rejects_reading_a_typed_disc_partition_handoff_after_the_game_id_pointer_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_3184, 0x8000_0020).unwrap();

    let handoff_error = machine.read_bootstrap_disc_partition_handoff().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine low-memory game id pointer word at 0x80003184 points to 0x80000020 instead of the disc id at 0x80000000"
    );
}

#[test]
fn rejects_reading_a_typed_disc_partition_handoff_after_the_running_game_id_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_3180, 0x524D_474A).unwrap();

    let handoff_error = machine.read_bootstrap_disc_partition_handoff().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine low-memory running game id word at 0x80003180 has 0x524D474A but the disc id prefix at 0x80000000 is 0x524D4745"
    );
}

#[test]
fn rejects_reading_a_typed_disc_partition_handoff_after_the_partition_type_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_3194, 1).unwrap();

    let handoff_error = machine.read_bootstrap_disc_partition_handoff().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine low-memory partition type word has 0x00000001 instead of the data partition type 0x00000000"
    );
}

#[test]
fn rejects_reading_a_typed_disc_partition_handoff_after_the_partition_offset_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_3198, 0x0001_5000).unwrap();

    let handoff_error = machine.read_bootstrap_disc_partition_handoff().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine low-memory partition offset word has 0x00015000 but the retained typed handoff expects 0x00014000"
    );
}

#[test]
fn rejects_reading_a_typed_bootstrap_system_configuration_after_the_mem1_size_words_drift() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_00F0, 0x0170_0000).unwrap();

    let configuration_error = machine.read_bootstrap_system_configuration().unwrap_err();

    assert_eq!(
        configuration_error.message(),
        "wii machine low-memory MEM1 size word at 0x80000028 has 0x01800000 but the simulated MEM1 size word at 0x800000F0 has 0x01700000"
    );
}

#[test]
fn rejects_reading_a_typed_bootstrap_system_configuration_after_the_tv_mode_drifts_outside_the_seeded_range() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_00CC, 2).unwrap();

    let configuration_error = machine.read_bootstrap_system_configuration().unwrap_err();

    assert_eq!(
        configuration_error.message(),
        "wii machine low-memory TV mode word at 0x800000CC has unsupported value 0x00000002"
    );
}

#[test]
fn rejects_reading_a_typed_bootstrap_system_configuration_after_the_tv_mode_drifts_away_from_the_retained_configuration() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8000_00CC, 0).unwrap();

    let configuration_error = machine.read_bootstrap_system_configuration().unwrap_err();

    assert_eq!(
        configuration_error.message(),
        "wii machine low-memory TV mode word at 0x800000CC has 0x00000000 but the retained typed configuration expects 0x00000001"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_bootstrap_state_after_the_report_stub_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8130_0000, 0x6000_0000).unwrap();

    let bootstrap_error = machine.read_apploader_bootstrap_state().unwrap_err();

    assert_eq!(
        bootstrap_error.message(),
        "wii machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
    );
}

#[test]
fn reads_the_live_apploader_transfer_request_during_the_active_main_callback_after_retaining_the_callback_table() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();
    seed_apploader_transfer_request(&mut machine, WiiMachineApploaderTransferRequest::new(0x8000_3200, 0x20, 0x0C10));

    assert_eq!(
        machine.read_apploader_bootstrap_state().unwrap(),
        WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3200, 0x20, 0x0C10)
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_report_stub_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8130_0000, 0x6000_0000).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_a_staged_section_word_drifts() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let drifted_section = &main_dol_image.sections()[0];
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .write_main_ram_u32(drifted_section.load_address(), 0x6000_0000)
        .unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!(
            "wii machine staged main DOL section byte at 0x{:08X} has 0x60 but the retained typed image has 0x{:02X}",
            drifted_section.load_address(),
            drifted_section.bytes()[0]
        )
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_staged_bss_drifts() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let bss_start_address = main_dol_image.bss_start_address();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(bss_start_address, 0xA5).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!("wii machine staged main DOL bss byte at 0x{bss_start_address:08X} has 0xA5 instead of 0x00")
    );
}

#[test]
fn retains_the_typed_apploader_bootstrap_state_after_the_close_callback_word_drifts_before_main_dol_ready() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8000_4008, 0).unwrap();

    assert_eq!(
        machine.read_apploader_bootstrap_state().unwrap(),
        standard_main_loop_apploader_bootstrap_state()
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_state_outside_the_callback_phases() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let callback_error = machine.read_apploader_callback_state().unwrap_err();

    assert_eq!(
        callback_error.message(),
        "wii machine apploader callback state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_state_after_the_init_callback_entry_point_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .recapture_broadway_boot_execution_state_with_entry_point_for_test(0x8120_0050, false)
        .unwrap();

    let callback_error = machine.read_apploader_callback_state().unwrap_err();

    assert_eq!(
        callback_error.message(),
        "wii machine apploader init callback state program counter has 0x81200050 but the staged callback entry point is 0x81200040"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_state_after_the_main_callback_has_already_returned() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    let callback_error = machine.read_apploader_callback_state().unwrap_err();

    assert_eq!(
        callback_error.message(),
        "wii machine apploader main callback state must not expose a completed return value in r3 while the callback is still in flight"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_completion_state_outside_the_callback_phases() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let completion_error = machine.read_apploader_callback_completion_state().unwrap_err();

    assert_eq!(
        completion_error.message(),
        "wii machine apploader callback completion state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
    );
}

#[test]
fn rejects_reading_a_typed_main_dol_handoff_state_after_a_completed_return_value_reappears() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_for_test(true)
        .unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
}

#[test]
fn rejects_reading_a_typed_main_dol_handoff_state_after_the_machine_state_register_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_with_machine_state_register_for_test(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), false)
        .unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
}

#[test]
fn rejects_reading_a_typed_main_dol_handoff_state_after_the_entry_point_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_with_entry_point_for_test(0x8000_3400, false)
        .unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_a_typed_main_dol_handoff_state_before_the_main_dol_boundary_is_active() {
    let load_report = build_standard_wii_load_report();
    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is entry"
    );
}
