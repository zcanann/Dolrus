use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{ArmExceptionKind, enter_exception, should_execute_arm_opcode};

use crate::arm7tdmi_arm_exception_execution_outcome::Arm7tdmiArmExceptionExecutionOutcome;
use crate::arm7tdmi_arm_exception_opcode::{Arm7tdmiArmExceptionOpcode, decode_arm7tdmi_arm_exception_opcode};

const ARM7TDMI_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS: u32 = 0x0000_0004;
const ARM7TDMI_SOFTWARE_INTERRUPT_VECTOR_ADDRESS: u32 = 0x0000_0008;

pub fn try_execute_arm7tdmi_arm_exception_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmExceptionExecutionOutcome>, DolrusError> {
    let Some(exception_opcode) = decode_arm7tdmi_arm_exception_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm7tdmi_arm_exception_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(Arm7tdmiArmExceptionExecutionOutcome::ConditionFailed));
    }

    let execution_outcome = match exception_opcode {
        Arm7tdmiArmExceptionOpcode::SoftwareInterrupt { immediate } => {
            enter_exception(register_file, ArmExceptionKind::SoftwareInterrupt, ARM7TDMI_SOFTWARE_INTERRUPT_VECTOR_ADDRESS)?;
            Arm7tdmiArmExceptionExecutionOutcome::SoftwareInterrupt { immediate }
        }
        Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode } => {
            enter_exception(
                register_file,
                ArmExceptionKind::UndefinedInstruction,
                ARM7TDMI_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            )?;
            Arm7tdmiArmExceptionExecutionOutcome::UndefinedInstruction { opcode }
        }
    };

    Ok(Some(execution_outcome))
}

fn arm7tdmi_arm_exception_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi ARM exception execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};

    use super::try_execute_arm7tdmi_arm_exception_opcode;
    use crate::arm7tdmi_arm_exception_execution_outcome::Arm7tdmiArmExceptionExecutionOutcome;

    #[test]
    fn ignores_non_matching_arm_exception_opcodes() {
        let mut register_file = ArmRegisterFile::default();

        let data_processing_execution_outcome = try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, 0xE3A0_0001).unwrap();
        let branch_execution_outcome = try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, 0xEA00_0001).unwrap();

        assert_eq!(data_processing_execution_outcome, None);
        assert_eq!(branch_execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_registers() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, 0x0F12_3456).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmExceptionExecutionOutcome::ConditionFailed));
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::System
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0008
        );
    }

    #[test]
    fn enters_supervisor_mode_for_arm_software_interrupts() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_negative(true);
        current_program_status_register.set_carry(true);
        current_program_status_register.set_fiq_disabled(true);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        let previous_program_status_register = register_file.program_status_register();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0108)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, 0xEF12_3456).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmExceptionExecutionOutcome::SoftwareInterrupt { immediate: 0x0012_3456 })
        );
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Supervisor
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert!(register_file.program_status_register().negative());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().irq_disabled());
        assert!(register_file.program_status_register().fiq_disabled());
        assert_eq!(register_file.saved_program_status_register().unwrap(), previous_program_status_register);
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0104);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_0010
        );
    }

    #[test]
    fn enters_undefined_mode_for_arm7tdmi_undefined_instruction_traps() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_zero(true);
        current_program_status_register.set_overflow(true);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        let previous_program_status_register = register_file.program_status_register();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0208)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, 0xEE12_3456).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmExceptionExecutionOutcome::UndefinedInstruction { opcode: 0xEE12_3456 })
        );
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Undefined
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().overflow());
        assert!(register_file.program_status_register().irq_disabled());
        assert_eq!(register_file.saved_program_status_register().unwrap(), previous_program_status_register);
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0204);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_000C
        );

        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0300_005C)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, 0xE08C_62FF).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmExceptionExecutionOutcome::UndefinedInstruction { opcode: 0xE08C_62FF })
        );
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Undefined
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0300_0058);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_000C
        );
    }

    #[test]
    fn rejects_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();

        let error = try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, 0xEF00_0000).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi ARM exception execution requires ARM state");
    }
}
