use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{ArmExceptionKind, enter_exception};

use crate::arm7tdmi_thumb_exception_execution_outcome::Arm7tdmiThumbExceptionExecutionOutcome;
use crate::arm7tdmi_thumb_exception_opcode::{Arm7tdmiThumbExceptionOpcode, decode_arm7tdmi_thumb_exception_opcode};

const ARM7TDMI_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS: u32 = 0x0000_0004;
const ARM7TDMI_SOFTWARE_INTERRUPT_VECTOR_ADDRESS: u32 = 0x0000_0008;

pub fn try_execute_arm7tdmi_thumb_exception_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u16,
) -> Result<Option<Arm7tdmiThumbExceptionExecutionOutcome>, DolrusError> {
    let Some(exception_opcode) = decode_arm7tdmi_thumb_exception_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
        return Err(arm7tdmi_thumb_exception_execution_mode_error());
    }

    let execution_outcome = match exception_opcode {
        Arm7tdmiThumbExceptionOpcode::SoftwareInterrupt { immediate } => {
            enter_exception(register_file, ArmExceptionKind::SoftwareInterrupt, ARM7TDMI_SOFTWARE_INTERRUPT_VECTOR_ADDRESS)?;
            Arm7tdmiThumbExceptionExecutionOutcome::SoftwareInterrupt { immediate }
        }
        Arm7tdmiThumbExceptionOpcode::UndefinedInstruction { comment_field } => {
            enter_exception(
                register_file,
                ArmExceptionKind::UndefinedInstruction,
                ARM7TDMI_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            )?;
            Arm7tdmiThumbExceptionExecutionOutcome::UndefinedInstruction { comment_field }
        }
    };

    Ok(Some(execution_outcome))
}

fn arm7tdmi_thumb_exception_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi Thumb exception execution requires Thumb state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};

    use super::try_execute_arm7tdmi_thumb_exception_opcode;
    use crate::arm7tdmi_thumb_exception_execution_outcome::Arm7tdmiThumbExceptionExecutionOutcome;

    #[test]
    fn ignores_non_matching_thumb_exception_opcodes() {
        let mut register_file = thumb_register_file();

        let conditional_branch_execution_outcome = try_execute_arm7tdmi_thumb_exception_opcode(&mut register_file, 0xD001).unwrap();
        let branch_exchange_execution_outcome = try_execute_arm7tdmi_thumb_exception_opcode(&mut register_file, 0xBE00).unwrap();

        assert_eq!(conditional_branch_execution_outcome, None);
        assert_eq!(branch_exchange_execution_outcome, None);
    }

    #[test]
    fn enters_supervisor_mode_for_thumb_software_interrupts() {
        let mut register_file = thumb_register_file();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_negative(true);
        current_program_status_register.set_carry(true);
        current_program_status_register.set_fiq_disabled(true);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        let previous_program_status_register = register_file.program_status_register();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_thumb_exception_opcode(&mut register_file, 0xDFAB).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbExceptionExecutionOutcome::SoftwareInterrupt { immediate: 0xAB })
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
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0102);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_0010
        );
    }

    #[test]
    fn enters_undefined_mode_for_thumb_undefined_instruction_classes() {
        let mut register_file = thumb_register_file();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_zero(true);
        current_program_status_register.set_overflow(true);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        let previous_program_status_register = register_file.program_status_register();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0206)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_thumb_exception_opcode(&mut register_file, 0xDE34).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbExceptionExecutionOutcome::UndefinedInstruction { comment_field: 0x34 })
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
    }

    #[test]
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();

        let error = try_execute_arm7tdmi_thumb_exception_opcode(&mut register_file, 0xDF00).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi Thumb exception execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        register_file
    }
}
