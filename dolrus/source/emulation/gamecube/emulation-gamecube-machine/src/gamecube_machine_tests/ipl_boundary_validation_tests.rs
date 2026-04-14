use crate::GameCubeMachine;

use super::test_support::{build_gamecube_load_report_with_ipl, transition_machine_to_main_dol_ready};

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
