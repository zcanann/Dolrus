use crate::{
    GameCubeMachine, GameCubeMachineApploaderCallbackCompletionState, GameCubeMachineApploaderCallbackKind, GameCubeMachineApploaderMainLoopDisposition,
};

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report};

#[test]
fn executes_the_staged_apploader_entry_stub_and_exposes_a_typed_completion_state() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(
        machine.read_apploader_callback_completion_state().unwrap(),
        GameCubeMachineApploaderCallbackCompletionState::new(
            GameCubeMachineApploaderCallbackKind::Entry,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            None,
        )
    );
}

#[test]
fn preserves_post_ipl_bootstrap_registers_in_the_entry_completion_state() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(
        machine.read_apploader_callback_completion_state().unwrap(),
        GameCubeMachineApploaderCallbackCompletionState::new(
            GameCubeMachineApploaderCallbackKind::Entry,
            load_report.cpu_model().default_machine_state_register,
            0x815E_DCA8,
            0x814B_5B20,
            0x814B_4FC0,
            None,
        )
    );
}

#[test]
fn executes_the_staged_apploader_init_stub_and_exposes_a_typed_completion_state() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(
        machine.read_apploader_callback_completion_state().unwrap(),
        GameCubeMachineApploaderCallbackCompletionState::new(
            GameCubeMachineApploaderCallbackKind::Init,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            None,
        )
    );
}

#[test]
fn executes_the_staged_apploader_main_and_close_stubs_and_exposes_typed_completion_states() {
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

    assert_eq!(
        machine.read_apploader_callback_completion_state().unwrap(),
        GameCubeMachineApploaderCallbackCompletionState::new(
            GameCubeMachineApploaderCallbackKind::Main,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            Some(1),
        )
    );

    let first_loop_disposition = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(first_loop_disposition, GameCubeMachineApploaderMainLoopDisposition::Continue);
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(
        machine.read_apploader_callback_completion_state().unwrap(),
        GameCubeMachineApploaderCallbackCompletionState::new(
            GameCubeMachineApploaderCallbackKind::Main,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            Some(0),
        )
    );

    let second_loop_disposition = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(second_loop_disposition, GameCubeMachineApploaderMainLoopDisposition::AdvanceToClose);
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(
        machine.read_apploader_callback_completion_state().unwrap(),
        GameCubeMachineApploaderCallbackCompletionState::new(
            GameCubeMachineApploaderCallbackKind::Close,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0,
            0,
            Some(0x8000_3100),
        )
    );
}
