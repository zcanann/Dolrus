use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::super::GbaMachine;

pub(in super::super::super) fn read_program_status_register(machine: &GbaMachine) -> ArmProgramStatusRegister {
    machine.arm7tdmi_register_file().program_status_register()
}

pub(in super::super::super) fn read_saved_program_status_register(machine: &GbaMachine) -> ArmProgramStatusRegister {
    machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap()
}

pub(in super::super::super) fn assert_program_status_register(
    machine: &GbaMachine,
    expected_program_status_register: ArmProgramStatusRegister,
) {
    assert_eq!(read_program_status_register(machine), expected_program_status_register);
}

pub(in super::super::super) fn assert_saved_program_status_register(
    machine: &GbaMachine,
    expected_saved_program_status_register: ArmProgramStatusRegister,
) {
    assert_eq!(read_saved_program_status_register(machine), expected_saved_program_status_register);
}

pub(in super::super::super) fn assert_missing_saved_program_status_register(machine: &GbaMachine) {
    assert!(
        !read_program_status_register(machine)
            .try_privilege_mode()
            .unwrap()
            .has_saved_program_status_register()
    );
}

pub(in super::super::super) fn assert_program_status_register_execution_mode(
    program_status_register: ArmProgramStatusRegister,
    expected_execution_mode: ArmExecutionMode,
) {
    assert_eq!(program_status_register.execution_mode(), expected_execution_mode);
}

pub(in super::super::super) fn assert_program_status_register_privilege_mode(
    program_status_register: ArmProgramStatusRegister,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    assert_eq!(program_status_register.try_privilege_mode().unwrap(), expected_privilege_mode);
}
