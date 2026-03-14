use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmProgramStatusRegister, ArmRegisterFile};

use crate::arm_data_processing_flag_updates::{
    apply_arm_addition_flags, apply_arm_addition_flags_with_carry, apply_arm_logical_flags, apply_arm_subtraction_flags,
    apply_arm_subtraction_flags_with_borrow,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmFlagUpdateAction {
    Logical {
        result_value: u32,
        shifter_carry_out: bool,
    },
    Addition {
        left_operand: u32,
        right_operand: u32,
        carry_in: bool,
        result_value: u32,
    },
    Subtraction {
        left_operand: u32,
        right_operand: u32,
        borrow_in: bool,
        result_value: u32,
    },
}

pub(crate) fn resolve_data_processing_program_status_register_update(
    register_file: &ArmRegisterFile,
    destination_register_index: usize,
    set_condition_flags: bool,
    flag_update_action: ArmFlagUpdateAction,
) -> Result<Option<ArmProgramStatusRegister>, DolrusError> {
    if !set_condition_flags {
        return Ok(None);
    }

    let current_program_status_register = register_file.program_status_register();
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
        && current_program_status_register
            .try_privilege_mode()?
            .has_saved_program_status_register()
    {
        return Ok(Some(register_file.saved_program_status_register()?));
    }

    let mut updated_program_status_register = current_program_status_register;
    apply_flag_update(&mut updated_program_status_register, flag_update_action);
    Ok(Some(updated_program_status_register))
}

pub(crate) fn apply_data_processing_program_status_register_update(
    register_file: &mut ArmRegisterFile,
    updated_program_status_register: Option<ArmProgramStatusRegister>,
) -> Result<(), DolrusError> {
    if let Some(program_status_register) = updated_program_status_register {
        register_file.apply_cpsr(program_status_register)?;
    }

    Ok(())
}

fn apply_flag_update(
    program_status_register: &mut ArmProgramStatusRegister,
    flag_update_action: ArmFlagUpdateAction,
) {
    match flag_update_action {
        ArmFlagUpdateAction::Logical {
            result_value,
            shifter_carry_out,
        } => apply_arm_logical_flags(program_status_register, result_value, shifter_carry_out),
        ArmFlagUpdateAction::Addition {
            left_operand,
            right_operand,
            carry_in,
            result_value,
        } => {
            if carry_in {
                apply_arm_addition_flags_with_carry(program_status_register, left_operand, right_operand, true, result_value);
            } else {
                apply_arm_addition_flags(program_status_register, left_operand, right_operand, result_value);
            }
        }
        ArmFlagUpdateAction::Subtraction {
            left_operand,
            right_operand,
            borrow_in,
            result_value,
        } => {
            if borrow_in {
                apply_arm_subtraction_flags_with_borrow(program_status_register, left_operand, right_operand, true, result_value);
            } else {
                apply_arm_subtraction_flags(program_status_register, left_operand, right_operand, result_value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};

    use super::{ArmFlagUpdateAction, apply_data_processing_program_status_register_update, resolve_data_processing_program_status_register_update};

    #[test]
    fn skips_program_status_register_updates_when_flags_are_not_requested() {
        let register_file = ArmRegisterFile::default();

        let updated_program_status_register = resolve_data_processing_program_status_register_update(
            &register_file,
            1,
            false,
            ArmFlagUpdateAction::Logical {
                result_value: 0x8000_0000,
                shifter_carry_out: true,
            },
        )
        .unwrap();

        assert_eq!(updated_program_status_register, None);
    }

    #[test]
    fn restores_saved_program_status_register_for_privileged_program_counter_writes() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();

        let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
        saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
        register_file
            .set_saved_program_status_register(saved_program_status_register)
            .unwrap();

        let updated_program_status_register = resolve_data_processing_program_status_register_update(
            &register_file,
            15,
            true,
            ArmFlagUpdateAction::Logical {
                result_value: 0,
                shifter_carry_out: false,
            },
        )
        .unwrap();

        assert_eq!(updated_program_status_register, Some(saved_program_status_register));
    }

    #[test]
    fn applies_data_processing_flag_updates_to_the_current_program_status_register() {
        let mut register_file = ArmRegisterFile::default();

        let updated_program_status_register = resolve_data_processing_program_status_register_update(
            &register_file,
            1,
            true,
            ArmFlagUpdateAction::Logical {
                result_value: 0x8000_0000,
                shifter_carry_out: true,
            },
        )
        .unwrap();

        apply_data_processing_program_status_register_update(&mut register_file, updated_program_status_register).unwrap();

        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
    }
}
