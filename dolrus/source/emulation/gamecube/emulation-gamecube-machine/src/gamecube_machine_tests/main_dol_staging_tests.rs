use crate::{GameCubeMachine, GameCubeMachineGekkoBootPhase};

use super::test_support::build_standard_gamecube_load_report;

#[test]
fn stages_the_typed_main_dol_into_mem1_for_direct_disc_boot() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::MainDolReady);
    assert_eq!(machine.gekko_boot_state().program_counter(), main_dol_image.entry_point_address());
    for section in main_dol_image.sections() {
        assert_eq!(
            machine
                .read_main_ram_bytes(section.load_address(), section.byte_count())
                .unwrap(),
            section.bytes()
        );
    }
    assert_eq!(
        machine
            .read_main_ram_bytes(main_dol_image.bss_start_address(), usize::try_from(main_dol_image.bss_byte_count()).unwrap())
            .unwrap(),
        &vec![0; usize::try_from(main_dol_image.bss_byte_count()).unwrap()]
    );
}

#[test]
fn boots_to_the_main_dol_ready_boundary_in_one_call() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine.boot_main_dol_from_load_report(&load_report).unwrap();

    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::MainDolReady);
    assert_eq!(machine.gekko_boot_state().program_counter(), main_dol_image.entry_point_address());
}

#[test]
fn rejects_restaging_the_main_dol_after_the_ready_boundary_is_reached() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    let stage_error = machine
        .stage_main_dol_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        stage_error.message(),
        "gamecube machine can only stage the main DOL during the entry or boot-dol phases but the current phase is main-dol-ready"
    );
}
