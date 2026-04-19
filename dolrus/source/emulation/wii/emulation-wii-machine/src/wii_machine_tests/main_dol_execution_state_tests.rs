use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::WiiMachine;

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_wii_load_report, transition_machine_to_main_dol_ready};

#[test]
fn materializes_a_cpu_owned_broadway_execution_state_after_main_dol_staging() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(5, 0x8000_3200)
        .unwrap();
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
    machine.capture_main_dol_execution_state(&execution_state);

    let recaptured_execution_state = machine.read_main_dol_execution_state().unwrap();

    assert_eq!(recaptured_execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(recaptured_execution_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(recaptured_execution_state.general_purpose_register(5).unwrap(), 0x8000_3200);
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
    assert_eq!(recaptured_execution_state.link_register(), 0);
    assert_eq!(recaptured_execution_state.program_counter(), 0x8000_3100);
    assert_eq!(
        recaptured_execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );

    let launch_state = machine.read_main_dol_launch_state().unwrap();
    assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(launch_state.link_register(), 0);
    assert_eq!(launch_state.program_counter(), 0x8000_3100);
    assert_eq!(
        launch_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn boots_to_a_cpu_owned_broadway_execution_state_in_one_call() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let execution_state = machine
        .boot_main_dol_execution_state_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(execution_state.condition_register(), 0);
    assert_eq!(execution_state.count_register(), 0);
    assert_eq!(execution_state.link_register(), 0);
    assert_eq!(execution_state.program_counter(), 0x8000_3100);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn rejects_reading_the_main_dol_execution_state_before_the_main_dol_is_ready() {
    let load_report = build_standard_wii_load_report();
    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let execution_state_error = machine.read_main_dol_execution_state().unwrap_err();

    assert_eq!(
        execution_state_error.message(),
        "wii machine broadway launch state requires the main-dol-ready phase but the current phase is entry"
    );
}

#[test]
fn rejects_reading_the_main_dol_execution_state_after_the_fst_layout_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8000_0034, 0x817F_EC60).unwrap();

    let execution_state_error = machine.read_main_dol_execution_state().unwrap_err();

    assert_eq!(
        execution_state_error.message(),
        "wii machine low-memory arena high word at 0x80000034 has 0x817FEC60 but the FST start word at 0x80000038 has 0x817FF700"
    );
}

#[test]
fn rejects_reading_the_main_dol_execution_state_after_a_staged_section_word_drifts() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let drifted_section = &main_dol_image.sections()[0];
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .write_main_ram_u32(drifted_section.load_address(), 0x6000_0000)
        .unwrap();

    let execution_state_error = machine.read_main_dol_execution_state().unwrap_err();

    assert_eq!(
        execution_state_error.message(),
        format!(
            "wii machine staged main DOL section byte at 0x{:08X} has 0x60 but the retained typed image has 0x{:02X}",
            drifted_section.load_address(),
            drifted_section.bytes()[0]
        )
    );
}
