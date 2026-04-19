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
fn preserves_modeled_ppc_control_state_across_gekko_boot_execution_state_round_trips() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let mut execution_state = machine.read_gekko_boot_execution_state().unwrap();
    execution_state.set_condition_register(0x4000_2000);
    execution_state.set_count_register(0x1357_9BDF);
    execution_state.set_fixed_point_exception_register(emulation_powerpc_core::PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));
    execution_state.set_data_storage_interrupt_status_register(0x4200_0000);
    execution_state.set_data_address_register(0x9000_3200);
    execution_state.set_decrementer(0xCAFE_BABE);
    execution_state.set_pending_decrementer_exception(true);
    execution_state.set_hid0_register(0x1357_0001);
    execution_state.set_hid1_register(0x2468_0002);
    execution_state.set_hid2_register(0x369C_0003);
    execution_state.set_sdr1(0x1234_0000);
    execution_state.set_segment_register(2, 0x9000_0002).unwrap();
    execution_state.set_segment_register(15, 0xF000_000F).unwrap();
    execution_state.set_bat_register(0, 0x9123_1FFE).unwrap();
    execution_state.set_bat_register(9, 0x0123_0002).unwrap();
    execution_state.set_sprg_register(0, 0x1111_0000).unwrap();
    execution_state.set_sprg_register(3, 0x4444_0003).unwrap();
    execution_state.set_srr0(0x8000_3400);
    execution_state.set_srr1(0x4000_0020);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);
    machine.capture_gekko_boot_execution_state_for_test(&execution_state, false);

    let recaptured_execution_state = machine.read_gekko_boot_execution_state().unwrap();

    assert_eq!(recaptured_execution_state.condition_register(), 0x4000_2000);
    assert_eq!(recaptured_execution_state.count_register(), 0x1357_9BDF);
    assert_eq!(
        recaptured_execution_state.fixed_point_exception_register(),
        emulation_powerpc_core::PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12)
    );
    assert_eq!(recaptured_execution_state.data_storage_interrupt_status_register(), 0x4200_0000);
    assert_eq!(recaptured_execution_state.data_address_register(), 0x9000_3200);
    assert_eq!(recaptured_execution_state.decrementer(), 0xCAFE_BABE);
    assert!(recaptured_execution_state.pending_decrementer_exception());
    assert_eq!(recaptured_execution_state.hid0_register(), 0x1357_0001);
    assert_eq!(recaptured_execution_state.hid1_register(), 0x2468_0002);
    assert_eq!(recaptured_execution_state.hid2_register(), 0x369C_0003);
    assert_eq!(recaptured_execution_state.sdr1(), 0x1234_0000);
    assert_eq!(recaptured_execution_state.segment_register(2).unwrap(), 0x9000_0002);
    assert_eq!(recaptured_execution_state.segment_register(15).unwrap(), 0xF000_000F);
    assert_eq!(recaptured_execution_state.bat_register(0).unwrap(), 0x9123_1FFE);
    assert_eq!(recaptured_execution_state.bat_register(9).unwrap(), 0x0123_0002);
    assert_eq!(recaptured_execution_state.sprg_register(0).unwrap(), 0x1111_0000);
    assert_eq!(recaptured_execution_state.sprg_register(3).unwrap(), 0x4444_0003);
    assert_eq!(recaptured_execution_state.srr0(), 0x8000_3400);
    assert_eq!(recaptured_execution_state.srr1(), 0x4000_0020);
    assert_eq!(recaptured_execution_state.time_base(), 0x0123_4567_89AB_CDEF);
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
