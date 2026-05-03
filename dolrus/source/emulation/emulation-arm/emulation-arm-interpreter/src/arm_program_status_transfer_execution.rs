use common_errors::DolrusError;
use emulation_arm_core::{ArmCondition, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};

use crate::arm_condition_gate::decode_arm_opcode_condition;
use crate::arm_immediate_operand::decode_arm_immediate_operand;
use crate::arm_program_status_transfer_execution_outcome::ArmProgramStatusTransferExecutionOutcome;
use crate::arm_program_status_transfer_opcode::{
    ArmProgramStatusTransferFieldMask, ArmProgramStatusTransferOpcode, ArmProgramStatusTransferStatusRegister, decode_arm_program_status_transfer_opcode,
};

const ARM_PROGRAM_STATUS_REGISTER_FLAG_BITS_MASK: u32 = 0xF000_0000;
const ARM_PROGRAM_STATUS_REGISTER_PRIVILEGED_CONTROL_BITS_MASK: u32 = 0x0000_00CF;
const ARM_PROGRAM_STATUS_REGISTER_STATE_BIT_MASK: u32 = 0x0000_0020;

pub fn try_execute_arm_program_status_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u32,
) -> Result<Option<ArmProgramStatusTransferExecutionOutcome>, DolrusError> {
    let Some(program_status_transfer_opcode) = decode_arm_program_status_transfer_opcode(opcode) else {
        return Ok(None);
    };

    execute_decoded_arm_program_status_transfer_opcode(register_file, decode_arm_opcode_condition(opcode), program_status_transfer_opcode).map(Some)
}

pub(crate) fn execute_decoded_arm_program_status_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    condition: ArmCondition,
    program_status_transfer_opcode: ArmProgramStatusTransferOpcode,
) -> Result<ArmProgramStatusTransferExecutionOutcome, DolrusError> {
    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm_program_status_transfer_execution_mode_error());
    }

    if !condition.is_met(register_file.program_status_register()) {
        return Ok(ArmProgramStatusTransferExecutionOutcome::ConditionFailed);
    }

    let execution_outcome = match program_status_transfer_opcode {
        ArmProgramStatusTransferOpcode::MoveFromProgramStatusRegister {
            source_status_register,
            destination_register_index,
        } => {
            let source_program_status_register = read_program_status_transfer_status_register(register_file, source_status_register)?;
            let register_value = source_program_status_register.bits();

            register_file.write_register(destination_register_index, register_value)?;
            ArmProgramStatusTransferExecutionOutcome::RegisterWrite {
                register_index: destination_register_index,
                value: register_value,
            }
        }
        ArmProgramStatusTransferOpcode::MoveRegisterToProgramStatusRegister {
            destination_status_register,
            field_mask,
            source_register_index,
        } => {
            let source_value = register_file.read_register(source_register_index)?;
            write_program_status_transfer_status_register(register_file, destination_status_register, field_mask, source_value)?
        }
        ArmProgramStatusTransferOpcode::MoveImmediateToProgramStatusRegister {
            destination_status_register,
            field_mask,
            rotate_right_bits,
            immediate_value,
        } => {
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            write_program_status_transfer_status_register(register_file, destination_status_register, field_mask, immediate_operand.value)?
        }
    };

    Ok(execution_outcome)
}

fn read_program_status_transfer_status_register(
    register_file: &ArmRegisterFile,
    source_status_register: ArmProgramStatusTransferStatusRegister,
) -> Result<ArmProgramStatusRegister, DolrusError> {
    match source_status_register {
        ArmProgramStatusTransferStatusRegister::Current => Ok(register_file.program_status_register()),
        ArmProgramStatusTransferStatusRegister::Saved => register_file.saved_program_status_register(),
    }
}

fn write_program_status_transfer_status_register(
    register_file: &mut ArmRegisterFile,
    destination_status_register: ArmProgramStatusTransferStatusRegister,
    field_mask: ArmProgramStatusTransferFieldMask,
    source_bits: u32,
) -> Result<ArmProgramStatusTransferExecutionOutcome, DolrusError> {
    let current_privilege_mode = register_file.program_status_register().try_privilege_mode()?;

    let updated_program_status_register = match destination_status_register {
        ArmProgramStatusTransferStatusRegister::Current => {
            let existing_program_status_register = register_file.program_status_register();
            let writable_mask = resolve_program_status_transfer_writable_mask(destination_status_register, field_mask, current_privilege_mode);
            let updated_program_status_register = apply_program_status_transfer_bits(existing_program_status_register, source_bits, writable_mask);

            register_file.apply_cpsr(updated_program_status_register)?;
            updated_program_status_register
        }
        ArmProgramStatusTransferStatusRegister::Saved => {
            let existing_program_status_register = register_file.saved_program_status_register()?;
            let writable_mask = resolve_program_status_transfer_writable_mask(destination_status_register, field_mask, current_privilege_mode);
            let updated_program_status_register = apply_program_status_transfer_bits(existing_program_status_register, source_bits, writable_mask);

            register_file.set_saved_program_status_register(updated_program_status_register)?;
            updated_program_status_register
        }
    };

    Ok(match destination_status_register {
        ArmProgramStatusTransferStatusRegister::Current => ArmProgramStatusTransferExecutionOutcome::CurrentProgramStatusRegisterWrite {
            value: updated_program_status_register,
        },
        ArmProgramStatusTransferStatusRegister::Saved => ArmProgramStatusTransferExecutionOutcome::SavedProgramStatusRegisterWrite {
            value: updated_program_status_register,
        },
    })
}

fn resolve_program_status_transfer_writable_mask(
    destination_status_register: ArmProgramStatusTransferStatusRegister,
    field_mask: ArmProgramStatusTransferFieldMask,
    current_privilege_mode: ArmPrivilegeMode,
) -> u32 {
    let mut writable_mask = 0;

    if field_mask.includes_flag_bits {
        writable_mask |= ARM_PROGRAM_STATUS_REGISTER_FLAG_BITS_MASK;
    }

    if !field_mask.includes_control_bits {
        return writable_mask;
    }

    writable_mask |= ARM_PROGRAM_STATUS_REGISTER_STATE_BIT_MASK;

    if matches!(destination_status_register, ArmProgramStatusTransferStatusRegister::Saved) || current_privilege_mode != ArmPrivilegeMode::User {
        writable_mask |= ARM_PROGRAM_STATUS_REGISTER_PRIVILEGED_CONTROL_BITS_MASK;
    }

    writable_mask
}

fn apply_program_status_transfer_bits(
    existing_program_status_register: ArmProgramStatusRegister,
    source_bits: u32,
    writable_mask: u32,
) -> ArmProgramStatusRegister {
    ArmProgramStatusRegister::from_bits((existing_program_status_register.bits() & !writable_mask) | (source_bits & writable_mask))
}

fn arm_program_status_transfer_execution_mode_error() -> DolrusError {
    DolrusError::new("arm program status transfer execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{
        ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile,
    };

    use super::try_execute_arm_program_status_transfer_opcode;
    use crate::arm_program_status_transfer_execution_outcome::ArmProgramStatusTransferExecutionOutcome;

    #[test]
    fn ignores_non_matching_opcodes() {
        let mut register_file = ArmRegisterFile::default();

        let data_processing_execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE3A0_0001).unwrap();
        let branch_execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xEA00_0001).unwrap();

        assert_eq!(data_processing_execution_outcome, None);
        assert_eq!(branch_execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_state() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0xA000_00F2).unwrap();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0x0129_F003).unwrap();

        assert_eq!(execution_outcome, Some(ArmProgramStatusTransferExecutionOutcome::ConditionFailed));
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::System
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(register_file.read_register(3).unwrap(), 0xA000_00F2);
    }

    #[test]
    fn reads_the_current_program_status_register_into_a_general_register() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = ArmProgramStatusRegister::from_bits(0);
        current_program_status_register.set_negative(true);
        current_program_status_register.set_carry(true);
        current_program_status_register.set_privilege_mode(ArmPrivilegeMode::Irq);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE10F_1000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmProgramStatusTransferExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: current_program_status_register.bits(),
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), current_program_status_register.bits());
    }

    #[test]
    fn reads_the_saved_program_status_register_in_exception_modes() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        let saved_program_status_register = ArmProgramStatusRegister::from_bits(0xA000_001F);
        register_file
            .set_saved_program_status_register(saved_program_status_register)
            .unwrap();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE14F_2000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmProgramStatusTransferExecutionOutcome::RegisterWrite {
                register_index: 2,
                value: saved_program_status_register.bits(),
            })
        );
        assert_eq!(register_file.read_register(2).unwrap(), saved_program_status_register.bits());
    }

    #[test]
    fn writes_the_current_program_status_register_and_switches_banks_when_control_bits_change() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F00)
            .unwrap();
        register_file.write_register(3, 0xA000_00F2).unwrap();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE129_F003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmProgramStatusTransferExecutionOutcome::CurrentProgramStatusRegisterWrite {
                value: ArmProgramStatusRegister::from_bits(0xA000_00F2),
            })
        );
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Irq
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Thumb);
        assert!(register_file.program_status_register().negative());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().irq_disabled());
        assert!(register_file.program_status_register().fiq_disabled());
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0
        );
    }

    #[test]
    fn writes_unrecognized_current_mode_bits_without_failing() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E00)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7FA0)
            .unwrap();
        register_file.write_register(3, 0xA000_001C).unwrap();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE129_F003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmProgramStatusTransferExecutionOutcome::CurrentProgramStatusRegisterWrite {
                value: ArmProgramStatusRegister::from_bits(0xA000_001C),
            })
        );
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Unrecognized(0x1C)
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E00
        );
    }

    #[test]
    fn owner_rom_style_msr_cpsr_bank_swap_uses_the_system_stack_without_corrupting_irq_state() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E66)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0300_0825)
            .unwrap();
        register_file.set_privilege_mode(ArmPrivilegeMode::Irq).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7FA0)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0300_0C6D)
            .unwrap();
        register_file
            .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0x6000_001F))
            .unwrap();
        register_file.write_register(3, 0xA000_001F).unwrap();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE129_F003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmProgramStatusTransferExecutionOutcome::CurrentProgramStatusRegisterWrite {
                value: ArmProgramStatusRegister::from_bits(0xA000_001F),
            })
        );
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::System
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E66
        );
        assert_eq!(register_file.read_register(14).unwrap(), 0x0300_0825);

        register_file.set_privilege_mode(ArmPrivilegeMode::Irq).unwrap();

        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7FA0
        );
        assert_eq!(register_file.read_register(14).unwrap(), 0x0300_0C6D);
        assert_eq!(
            register_file.saved_program_status_register().unwrap(),
            ArmProgramStatusRegister::from_bits(0x6000_001F)
        );
    }

    #[test]
    fn writes_the_saved_program_status_register_from_immediate_operands_without_touching_cpsr() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        let saved_program_status_register = ArmProgramStatusRegister::from_bits(0x0000_0013);
        register_file
            .set_saved_program_status_register(saved_program_status_register)
            .unwrap();
        let current_program_status_register = register_file.program_status_register();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE368_F480).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmProgramStatusTransferExecutionOutcome::SavedProgramStatusRegisterWrite {
                value: ArmProgramStatusRegister::from_bits(0x8000_0013),
            })
        );
        assert_eq!(
            register_file.saved_program_status_register().unwrap(),
            ArmProgramStatusRegister::from_bits(0x8000_0013)
        );
        assert_eq!(register_file.program_status_register(), current_program_status_register);
    }

    #[test]
    fn reads_the_saved_program_status_register_shadow_outside_exception_modes() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0x4000_001F))
            .unwrap();

        let execution_outcome = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE14F_1000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmProgramStatusTransferExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x4000_001F,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x4000_001F);
    }

    #[test]
    fn rejects_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();

        let error = try_execute_arm_program_status_transfer_opcode(&mut register_file, 0xE10F_1000).unwrap_err();

        assert_eq!(error.message(), "arm program status transfer execution requires ARM state");
    }
}
