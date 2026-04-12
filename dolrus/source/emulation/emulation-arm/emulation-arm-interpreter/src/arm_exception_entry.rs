use common_errors::DolrusError;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::arm_control_transfer_program_counter::prepare_program_counter_for_control_transfer;
use crate::arm_exception_kind::ArmExceptionKind;

pub fn enter_exception(
    register_file: &mut ArmRegisterFile,
    exception_kind: ArmExceptionKind,
    vector_address: u32,
) -> Result<(), DolrusError> {
    let previous_program_status_register = register_file.program_status_register();
    let current_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let target_privilege_mode = exception_kind.target_privilege_mode();

    register_file.set_privilege_mode(target_privilege_mode)?;
    register_file.set_saved_program_status_register(previous_program_status_register)?;
    register_file.write_register(
        ARM_LINK_REGISTER_INDEX,
        exception_kind.return_link_register_value(current_program_counter, previous_program_status_register.execution_mode()),
    )?;

    let mut exception_program_status_register = previous_program_status_register;
    exception_program_status_register.set_privilege_mode(target_privilege_mode);
    exception_program_status_register.set_execution_mode(ArmExecutionMode::Arm);
    exception_program_status_register.set_irq_disabled(true);

    register_file.apply_cpsr(exception_program_status_register)?;
    prepare_program_counter_for_control_transfer(register_file, vector_address, ArmExecutionMode::Arm)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};

    use super::enter_exception;
    use crate::arm_exception_kind::ArmExceptionKind;

    #[test]
    fn enters_irq_mode_and_preserves_the_previous_program_status_register() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        current_program_status_register.set_zero(true);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        enter_exception(&mut register_file, ArmExceptionKind::InterruptRequest, 0x0000_0018).unwrap();

        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Irq
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert!(register_file.program_status_register().irq_disabled());
        assert!(register_file.saved_program_status_register().unwrap().zero());
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0104);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_0020
        );
    }

    #[test]
    fn enters_supervisor_mode_for_software_interrupts() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_fiq_disabled(true);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_010C)
            .unwrap();

        enter_exception(&mut register_file, ArmExceptionKind::SoftwareInterrupt, 0x0000_0008).unwrap();

        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Supervisor
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0108);
        assert!(register_file.program_status_register().irq_disabled());
        assert!(register_file.program_status_register().fiq_disabled());
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_0010
        );
    }

    #[test]
    fn enters_undefined_mode_for_undefined_instruction_exceptions() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0102)
            .unwrap();

        enter_exception(&mut register_file, ArmExceptionKind::UndefinedInstruction, 0x0000_0004).unwrap();

        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Undefined
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0100);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_000C
        );
    }
}
