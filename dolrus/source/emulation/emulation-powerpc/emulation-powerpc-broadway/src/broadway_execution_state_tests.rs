use emulation_powerpc_core::{MachineStateRegister, PowerPcFixedPointExceptionRegister, PowerPcPrivilegeLevel};

use crate::{BroadwayExecutionState, BroadwayLaunchState};

#[test]
fn builds_execution_state_from_a_ready_to_run_launch_snapshot() {
    let execution_state = BroadwayExecutionState::from(BroadwayLaunchState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [
            0,
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ],
        0,
        0x8000_3100,
    ));

    assert_eq!(execution_state.program_counter(), 0x8000_3100);
    assert_eq!(execution_state.link_register(), 0);
    assert_eq!(execution_state.bat_register(0).unwrap(), 0);
    assert_eq!(execution_state.bat_register(15).unwrap(), 0);
    assert_eq!(execution_state.hid0_register(), 0x0011_C664);
    assert_eq!(execution_state.hid1_register(), 0x8000_0000);
    assert_eq!(execution_state.hid2_register(), 0xE000_0000);
    assert_eq!(execution_state.processor_version_register(), 0x0008_7000);
    assert_eq!(execution_state.sdr1(), 0);
    assert_eq!(execution_state.data_storage_interrupt_status_register(), 0);
    assert_eq!(execution_state.data_address_register(), 0);
    assert_eq!(execution_state.segment_register(0).unwrap(), 0);
    assert_eq!(execution_state.segment_register(15).unwrap(), 0);
    assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(execution_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
}

#[test]
fn allows_mutating_the_broadway_execution_state() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );

    execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));
    execution_state
        .set_general_purpose_register(3, 0x8000_3200)
        .unwrap();
    execution_state.set_condition_register(0x2468_0000);
    execution_state.set_fixed_point_exception_register(PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));
    execution_state.set_count_register(0x8123_4567);
    execution_state.set_data_storage_interrupt_status_register(0x4200_0000);
    execution_state.set_data_address_register(0x9000_3200);
    execution_state.set_decrementer(0x8000_0010);
    execution_state.set_pending_decrementer_exception(true);
    execution_state.set_link_register(0x9000_0000);
    execution_state.set_bat_register(0, 0x8123_1FFE).unwrap();
    execution_state.set_bat_register(15, 0x0000_0002).unwrap();
    execution_state.set_hid0_register(0x0011_C266);
    execution_state.set_hid1_register(0x8800_0000);
    execution_state.set_hid2_register(0xE100_0000);
    execution_state.set_sdr1(0x1234_0000);
    execution_state.set_segment_register(1, 0x2000_0001).unwrap();
    execution_state.set_segment_register(15, 0xF000_000F).unwrap();
    execution_state.set_sprg_register(2, 0x2468_ACE0).unwrap();
    execution_state.set_srr0(0x8000_3100);
    execution_state.set_srr1(0x0000_4030);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);
    execution_state.set_program_counter(0x8000_3200);

    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
    );
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3200);
    assert_eq!(execution_state.condition_register(), 0x2468_0000);
    assert_eq!(
        execution_state.fixed_point_exception_register(),
        PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12)
    );
    assert_eq!(execution_state.count_register(), 0x8123_4567);
    assert_eq!(execution_state.data_storage_interrupt_status_register(), 0x4200_0000);
    assert_eq!(execution_state.data_address_register(), 0x9000_3200);
    assert_eq!(execution_state.decrementer(), 0x8000_0010);
    assert!(execution_state.pending_decrementer_exception());
    assert_eq!(execution_state.link_register(), 0x9000_0000);
    assert_eq!(execution_state.bat_register(0).unwrap(), 0x8123_1FFE);
    assert_eq!(execution_state.bat_register(15).unwrap(), 0x0000_0002);
    assert_eq!(execution_state.hid0_register(), 0x0011_C266);
    assert_eq!(execution_state.hid1_register(), 0x8800_0000);
    assert_eq!(execution_state.hid2_register(), 0xE100_0000);
    assert_eq!(execution_state.processor_version_register(), 0x0008_7000);
    assert_eq!(execution_state.sdr1(), 0x1234_0000);
    assert_eq!(execution_state.segment_register(1).unwrap(), 0x2000_0001);
    assert_eq!(execution_state.segment_register(15).unwrap(), 0xF000_000F);
    assert_eq!(execution_state.sprg_register(2).unwrap(), 0x2468_ACE0);
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x0000_4030);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDEF);
    assert_eq!(execution_state.program_counter(), 0x8000_3200);
    assert_eq!(execution_state.general_purpose_registers().len(), 32);
}

#[test]
fn rejects_out_of_range_general_purpose_register_indexes() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );

    let read_error = execution_state.general_purpose_register(32).unwrap_err();
    let write_error = execution_state
        .set_general_purpose_register(32, 0x1234_5678)
        .unwrap_err();

    assert_eq!(read_error.message(), "broadway execution state register index 32 is out of range");
    assert_eq!(write_error.message(), "broadway execution state register index 32 is out of range");
}

#[test]
fn rejects_out_of_range_bat_register_indexes() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );

    let read_error = execution_state.bat_register(16).unwrap_err();
    let write_error = execution_state.set_bat_register(16, 0x1234_5678).unwrap_err();

    assert_eq!(read_error.message(), "broadway execution state BAT register index 16 is out of range");
    assert_eq!(write_error.message(), "broadway execution state BAT register index 16 is out of range");
}

#[test]
fn rejects_out_of_range_segment_register_indexes() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );

    let read_error = execution_state.segment_register(16).unwrap_err();
    let write_error = execution_state
        .set_segment_register(16, 0x1234_5678)
        .unwrap_err();

    assert_eq!(read_error.message(), "broadway execution state segment register index 16 is out of range");
    assert_eq!(write_error.message(), "broadway execution state segment register index 16 is out of range");
}

#[test]
fn reads_and_writes_condition_register_bits_and_fields() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );

    execution_state.set_condition_register(0x4000_0000);
    execution_state.set_condition_register_bit(2, true).unwrap();
    execution_state.set_condition_register_field(4, 0x2).unwrap();

    assert_eq!(execution_state.condition_register(), 0x6000_2000);
    assert_eq!(execution_state.condition_register_field(0).unwrap(), 0x6);
    assert_eq!(execution_state.condition_register_field(4).unwrap(), 0x2);
    assert!(execution_state.condition_register_bit(1).unwrap());
    assert!(execution_state.condition_register_bit(18).unwrap());
    assert!(execution_state.condition_register_bit(2).unwrap());
}

#[test]
fn rejects_out_of_range_condition_register_indexes() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );

    let bit_error = execution_state.condition_register_bit(32).unwrap_err();
    let field_error = execution_state
        .set_condition_register_field(8, 0xF)
        .unwrap_err();

    assert_eq!(bit_error.message(), "powerpc condition register bit index 32 is out of range");
    assert_eq!(field_error.message(), "powerpc condition register field index 8 is out of range");
}
