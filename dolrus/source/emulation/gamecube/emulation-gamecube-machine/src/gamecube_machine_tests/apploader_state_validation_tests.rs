use crate::{GameCubeMachine, GameCubeMachineApploaderBootstrapState, GameCubeMachineApploaderTransferRequest};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_gamecube_load_report, seed_apploader_transfer_request,
    standard_main_loop_apploader_bootstrap_state, transition_machine_to_main_dol_ready,
};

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
