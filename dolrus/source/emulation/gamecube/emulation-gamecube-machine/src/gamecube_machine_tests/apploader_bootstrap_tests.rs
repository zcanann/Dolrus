use crate::{GameCubeMachine, GameCubeMachineApploaderBootstrapState, GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineGekkoBootPhase};

use super::test_support::{
    build_standard_gamecube_load_report, seed_apploader_entry_function_table, seed_apploader_transfer_request, standard_apploader_function_table,
    standard_apploader_transfer_request,
};

#[test]
fn stages_the_apploader_bootstrap_image_and_seeds_gekko_entry_state() {
    let load_report = build_standard_gamecube_load_report();

    let machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_image = load_report.apploader_bootstrap_image();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    assert_eq!(
        machine
            .read_main_ram_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.byte_count())
            .unwrap(),
        apploader_bootstrap_image.bytes()
    );
    assert_eq!(
        machine.gekko_boot_state().machine_state_register(),
        load_report.cpu_model().default_machine_state_register
    );
    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::Entry);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0000);
    assert_eq!(machine.gekko_boot_state().link_register(), 0);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(
        machine.gekko_boot_state().general_purpose_register(3).unwrap(),
        apploader_bootstrap_surface.init_function_pointer_address()
    );
    assert_eq!(
        machine.gekko_boot_state().general_purpose_register(4).unwrap(),
        apploader_bootstrap_surface.main_function_pointer_address()
    );
    assert_eq!(
        machine.gekko_boot_state().general_purpose_register(5).unwrap(),
        apploader_bootstrap_surface.close_function_pointer_address()
    );
    assert_eq!(
        machine
            .read_apploader_bootstrap_state()
            .unwrap()
            .entry_function_table(),
        GameCubeMachineApploaderEntryFunctionTable::new(0, 0, 0)
    );
    assert_eq!(
        machine.read_apploader_bootstrap_state().unwrap(),
        GameCubeMachineApploaderBootstrapState::new(0, 0, 0, 0, 0, 0)
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.report_stub_address())
            .unwrap(),
        0x4E80_0020
    );
    assert_eq!(
        machine
            .read_apploader_bootstrap_state()
            .unwrap()
            .transfer_request(),
        crate::GameCubeMachineApploaderTransferRequest::new(0, 0, 0)
    );
}

#[test]
fn begins_the_apploader_init_call_from_the_entry_populated_callback_table() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    seed_apploader_entry_function_table(&mut machine, standard_apploader_function_table());

    machine.begin_apploader_init_call().unwrap();

    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::Init);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0040);
    assert_eq!(machine.gekko_boot_state().link_register(), 0);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(3).unwrap(), 0x8130_0000);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(4).unwrap(), 0x8000_3104);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(5).unwrap(), 0x8000_3108);
}

#[test]
fn begins_the_apploader_main_call_after_init() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    seed_apploader_entry_function_table(&mut machine, standard_apploader_function_table());
    machine.begin_apploader_init_call().unwrap();

    machine.begin_apploader_main_call().unwrap();

    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::Main);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0060);
    assert_eq!(machine.gekko_boot_state().link_register(), 0);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(3).unwrap(), 0x8130_0004);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(4).unwrap(), 0x8130_0008);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(5).unwrap(), 0x8130_000C);
    let read_error = machine.gekko_boot_state().try_call_return_value().unwrap_err();

    assert_eq!(
        read_error.message(),
        "gamecube machine gekko boot state does not have a completed call return value available yet"
    );
}

#[test]
fn rejects_apploader_init_call_before_the_entry_callback_populates_the_function_table() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let phase_error = machine.begin_apploader_init_call().unwrap_err();

    assert_eq!(
        phase_error.message(),
        "gamecube machine cannot begin the apploader init call before the entry callback populates the init function address"
    );
}

#[test]
fn writes_apploader_entry_callbacks_and_transfer_requests_into_the_fixed_bootstrap_surfaces() {
    let load_report = build_standard_gamecube_load_report();

    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    let function_table = standard_apploader_function_table();
    let transfer_request = standard_apploader_transfer_request();

    seed_apploader_entry_function_table(&mut machine, function_table);
    seed_apploader_transfer_request(&mut machine, transfer_request);

    let apploader_bootstrap_state = machine.read_apploader_bootstrap_state().unwrap();

    assert_eq!(apploader_bootstrap_state.entry_function_table(), function_table);
    assert_eq!(apploader_bootstrap_state.transfer_request(), transfer_request);
    assert_eq!(
        apploader_bootstrap_state,
        GameCubeMachineApploaderBootstrapState::new(
            function_table.init_function_address(),
            function_table.main_function_address(),
            function_table.close_function_address(),
            transfer_request.target_address(),
            transfer_request.byte_count(),
            transfer_request.disc_offset_word_units(),
        )
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.init_function_pointer_address())
            .unwrap(),
        0x8120_0040
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.main_function_pointer_address())
            .unwrap(),
        0x8120_0060
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.close_function_pointer_address())
            .unwrap(),
        0x8120_00A0
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.transfer_target_pointer_address())
            .unwrap(),
        0x8000_3100
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.transfer_length_pointer_address())
            .unwrap(),
        0x240
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.transfer_disc_offset_pointer_address())
            .unwrap(),
        0x0C00
    );
}
