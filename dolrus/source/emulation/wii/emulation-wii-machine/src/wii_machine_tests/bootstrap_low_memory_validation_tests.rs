use crate::WiiMachine;

use super::test_support::build_standard_wii_load_report;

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
