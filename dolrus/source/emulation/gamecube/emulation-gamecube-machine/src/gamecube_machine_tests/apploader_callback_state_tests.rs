use crate::{GameCubeMachine, GameCubeMachineApploaderCallbackKind, GameCubeMachineApploaderCallbackState, GameCubeMachineApploaderEntryFunctionTable};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report,
    standard_apploader_function_table,
};

#[test]
fn stages_the_apploader_bootstrap_image_and_exposes_a_typed_entry_callback_state() {
    let load_report = build_standard_gamecube_load_report();
    let machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    assert_eq!(
        machine.read_apploader_callback_state().unwrap(),
        GameCubeMachineApploaderCallbackState::new(
            GameCubeMachineApploaderCallbackKind::Entry,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            0x8120_0000,
            apploader_bootstrap_surface.init_function_pointer_address(),
            apploader_bootstrap_surface.main_function_pointer_address(),
            apploader_bootstrap_surface.close_function_pointer_address(),
        )
    );
}

#[test]
fn preserves_post_ipl_bootstrap_registers_in_the_typed_entry_callback_state() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();

    assert_eq!(
        machine.read_apploader_callback_state().unwrap(),
        GameCubeMachineApploaderCallbackState::new(
            GameCubeMachineApploaderCallbackKind::Entry,
            load_report.cpu_model().default_machine_state_register,
            0x815E_DCA8,
            0x814B_5B20,
            0x814B_4FC0,
            0x8120_0000,
            apploader_bootstrap_surface.init_function_pointer_address(),
            apploader_bootstrap_surface.main_function_pointer_address(),
            apploader_bootstrap_surface.close_function_pointer_address(),
        )
    );
}

#[test]
fn begins_the_apploader_init_call_from_the_entry_populated_callback_table() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();

    assert_eq!(
        machine.read_apploader_callback_state().unwrap(),
        GameCubeMachineApploaderCallbackState::new(
            GameCubeMachineApploaderCallbackKind::Init,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            standard_apploader_function_table().init_function_address(),
            apploader_bootstrap_surface.report_stub_address(),
            apploader_bootstrap_surface.main_function_pointer_address(),
            apploader_bootstrap_surface.close_function_pointer_address(),
        )
    );
}

#[test]
fn begins_the_apploader_main_call_after_init() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();

    assert_eq!(
        machine.read_apploader_callback_state().unwrap(),
        GameCubeMachineApploaderCallbackState::new(
            GameCubeMachineApploaderCallbackKind::Main,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            standard_apploader_function_table().main_function_address(),
            apploader_bootstrap_surface.transfer_target_pointer_address(),
            apploader_bootstrap_surface.transfer_length_pointer_address(),
            apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
        )
    );
}

#[test]
fn advances_to_a_typed_close_callback_state_after_the_main_loop_completes() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    let function_table = GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0098, 0x8120_00A0);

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
    machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(
        machine.read_apploader_callback_state().unwrap(),
        GameCubeMachineApploaderCallbackState::new(
            GameCubeMachineApploaderCallbackKind::Close,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            function_table.close_function_address(),
            0,
            apploader_bootstrap_surface.transfer_length_pointer_address(),
            apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
        )
    );
}
