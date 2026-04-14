use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::{GameCubeMachine, GameCubeMachineApploaderBootstrapState, GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineApploaderTransferRequest};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_gamecube_load_report_with_apploader_function_table, build_gamecube_load_report_with_ipl,
    build_standard_gamecube_load_report, seed_apploader_transfer_request, standard_main_loop_apploader_bootstrap_state, transition_machine_to_main_dol_ready,
};

#[test]
fn rejects_completing_an_apploader_main_call_result_outside_the_main_phase() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let complete_error = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        complete_error.message(),
        "gamecube machine can only complete an apploader main call from the main phase but the current phase is entry"
    );
}

#[test]
fn rejects_booting_the_main_dol_from_a_non_entry_phase() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();

    let boot_error = machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        boot_error.message(),
        "gamecube machine can only boot the main DOL from the entry phase but the current phase is init"
    );
}

#[test]
fn rejects_booting_the_main_dol_from_the_ipl_phase() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let boot_error = machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        boot_error.message(),
        "gamecube machine can only boot the main DOL from the entry phase but the current phase is ipl"
    );
}

#[test]
fn rejects_beginning_the_apploader_entry_handoff_outside_the_ipl_phase() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let handoff_error = machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine can only begin the apploader entry handoff from the ipl phase but the current phase is entry"
    );
}

#[test]
fn rejects_completing_an_apploader_close_call_result_outside_the_close_phase() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let complete_error = machine.complete_apploader_close_call().unwrap_err();

    assert_eq!(
        complete_error.message(),
        "gamecube machine can only complete an apploader close call from the close phase but the current phase is entry"
    );
}

#[test]
fn booting_the_main_dol_executes_the_init_callback_guard() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    machine.write_main_ram_u32(0x8120_0040, 0x4800_0000).unwrap();

    let boot_error = machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        boot_error.message(),
        "gamecube machine apploader init callback did not return to 0x00000000 within 256 executed instruction(s)"
    );
}

#[test]
fn rejects_advancing_apploader_main_toward_close_before_the_entry_callback_populates_the_close_address() {
    let load_report = build_gamecube_load_report_with_apploader_function_table(GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0));
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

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
        "gamecube machine cannot advance from the apploader main loop toward close before the entry callback populates the close function address"
    );
}

#[test]
fn rejects_apploader_transfer_requests_that_extend_past_the_disc_image() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    seed_apploader_transfer_request(&mut machine, GameCubeMachineApploaderTransferRequest::new(0x8000_3100, 0x20, 0x1139));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "gamecube optical disc image byte range 17636..17668 exceeds the disc size 17664"
    );
}

#[test]
fn rejects_executing_an_apploader_callback_after_the_main_dol_is_ready() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let execution_error = machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        execution_error.message(),
        "gamecube machine can only execute an apploader callback from the entry, init, main, or close phases but the current phase is main-dol-ready"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_bootstrap_state_after_the_report_stub_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8130_0000, 0x6000_0000).unwrap();

    let bootstrap_error = machine.read_apploader_bootstrap_state().unwrap_err();

    assert_eq!(
        bootstrap_error.message(),
        "gamecube machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
    );
}

#[test]
fn reads_the_live_apploader_transfer_request_during_the_active_main_callback_after_retaining_the_callback_table() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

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
    seed_apploader_transfer_request(&mut machine, GameCubeMachineApploaderTransferRequest::new(0x8000_3200, 0x20, 0x0C10));

    assert_eq!(
        machine.read_apploader_bootstrap_state().unwrap(),
        GameCubeMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3200, 0x20, 0x0C10)
    );
}

#[test]
fn retains_the_typed_apploader_bootstrap_state_after_the_close_callback_word_drifts_before_main_dol_ready() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8000_3108, 0).unwrap();

    assert_eq!(
        machine.read_apploader_bootstrap_state().unwrap(),
        standard_main_loop_apploader_bootstrap_state()
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_report_stub_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8130_0000, 0x6000_0000).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "gamecube machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_a_staged_section_byte_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let section_address = main_dol_image.sections()[0].load_address();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(section_address, 0xA5).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!("gamecube machine staged main DOL section byte at 0x{section_address:08X} has 0xA5 but the retained typed image has 0x7D")
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_staged_bss_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let bss_start_address = main_dol_image.bss_start_address();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(bss_start_address, 0xA5).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!("gamecube machine staged main DOL bss byte at 0x{bss_start_address:08X} has 0xA5 instead of 0x00")
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_state_outside_the_callback_phases() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let callback_error = machine.read_apploader_callback_state().unwrap_err();

    assert_eq!(
        callback_error.message(),
        "gamecube machine apploader callback state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_state_after_the_init_program_counter_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    let mut execution_state = machine.read_gekko_boot_execution_state().unwrap();
    execution_state.set_program_counter(0x8120_0050);
    machine.capture_gekko_boot_execution_state_for_test(&execution_state, false);

    let callback_error = machine.read_apploader_callback_state().unwrap_err();

    assert_eq!(
        callback_error.message(),
        "gamecube machine apploader init callback state program counter has 0x81200050 but the staged callback entry point is 0x81200040"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_state_after_the_main_callback_has_already_returned() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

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
        "gamecube machine apploader main callback state must not expose a completed return value in r3 while the callback is still in flight"
    );
}

#[test]
fn rejects_reading_a_typed_apploader_callback_completion_state_outside_the_callback_phases() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let completion_error = machine.read_apploader_callback_completion_state().unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gamecube machine apploader callback completion state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
    );
}

#[test]
fn rejects_executing_an_apploader_callback_when_it_does_not_return_before_the_guard_budget() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine.write_main_ram_u32(0x8120_0000, 0x4800_0000).unwrap();

    let execution_error = machine
        .execute_current_apploader_callback_from_main_ram_until_return(4)
        .unwrap_err();

    assert_eq!(
        execution_error.message(),
        "gamecube machine apploader entry callback did not return to 0x00000000 within 4 executed instruction(s)"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_a_completed_return_value_reappears() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let execution_state = machine.read_main_dol_execution_state().unwrap();
    machine.capture_gekko_boot_execution_state_for_test(&execution_state, true);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_the_machine_state_register_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_the_direct_boot_stack_pointer_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(1, 0x816F_FFE0)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r1 has 0x816FFFE0 instead of the retained bootstrap stack pointer 0x816FFFF0"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff r1 has 0x816FFFE0 instead of the retained bootstrap stack pointer 0x816FFFF0"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_the_post_ipl_small_data_area_base_drifts() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(13, 0x814B_4F00)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r13 has 0x814B4F00 instead of the retained bootstrap small data area base 0x814B4FC0"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff r13 has 0x814B4F00 instead of the retained bootstrap small data area base 0x814B4FC0"
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_a_retained_ipl_boot_header_byte_drifts() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(0x8000_0000, 0x52).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "gamecube machine retained IPL boot header byte at 0x80000000 has 0x52 but the retained typed handoff expects 0x47"
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_a_retained_ipl_bi2_byte_drifts() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(0x817F_DF80, 0xA5).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "gamecube machine retained IPL BI2 byte at 0x817FDF80 has 0xA5 but the retained typed handoff expects 0x00"
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_retained_ipl_bi2_location_word_drifts() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8000_00F4, 0x817F_DF00).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "gamecube machine retained IPL BI2 location word at 0x800000F4 has 0x817FDF00 instead of 0x817FDF80"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_the_entry_point_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(3, 0x8000_3400)
        .unwrap();
    execution_state.set_program_counter(0x8000_3400);
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
}
