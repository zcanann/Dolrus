use common_errors::DolrusError;
use emulation_powerpc_core::PowerPcFixedPointExceptionRegister;

pub const POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 1;
pub const POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 8;
pub const POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 9;
pub const POWERPC_SAVE_RESTORE_REGISTER_ZERO_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 26;
pub const POWERPC_SAVE_RESTORE_REGISTER_ONE_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 27;
pub const POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 26;
pub const POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 27;

pub trait PowerPcSpecialPurposeRegisterMoveExecutionState {
    fn special_purpose_register_move_context(&self) -> &'static str;

    fn fixed_point_exception_register_value(&self) -> PowerPcFixedPointExceptionRegister;

    fn count_register_value(&self) -> u32;

    fn link_register_value(&self) -> u32;

    fn save_restore_register_zero_value(&self) -> u32;

    fn save_restore_register_one_value(&self) -> u32;

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn set_fixed_point_exception_register_value(
        &mut self,
        fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
    );

    fn set_count_register_value(
        &mut self,
        count_register: u32,
    );

    fn set_link_register_value(
        &mut self,
        link_register: u32,
    );

    fn set_save_restore_register_zero_value(
        &mut self,
        save_restore_register_zero: u32,
    );

    fn set_save_restore_register_one_value(
        &mut self,
        save_restore_register_one: u32,
    );

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError>;

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_move_from_special_purpose_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    target_register_index: usize,
    special_purpose_register_index: u32,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSpecialPurposeRegisterMoveExecutionState,
{
    let special_purpose_register_value = match special_purpose_register_index {
        POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state
            .fixed_point_exception_register_value()
            .to_powerpc_bits(),
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.count_register_value(),
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.link_register_value(),
        POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.save_restore_register_zero_value(),
        POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.save_restore_register_one_value(),
        _ => {
            return Err(unsupported_special_purpose_register_move_error(
                execution_state.special_purpose_register_move_context(),
                instruction_word,
                current_instruction_address,
            ));
        }
    };

    execution_state.set_general_purpose_register_value(target_register_index, special_purpose_register_value)?;
    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_to_special_purpose_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    source_register_index: usize,
    special_purpose_register_index: u32,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSpecialPurposeRegisterMoveExecutionState,
{
    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    match special_purpose_register_index {
        POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_fixed_point_exception_register_value(PowerPcFixedPointExceptionRegister::from_powerpc_bits(source_register_value));
        }
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_count_register_value(source_register_value),
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_link_register_value(source_register_value),
        POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_save_restore_register_zero_value(source_register_value);
        }
        POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_save_restore_register_one_value(source_register_value);
        }
        _ => {
            return Err(unsupported_special_purpose_register_move_error(
                execution_state.special_purpose_register_move_context(),
                instruction_word,
                current_instruction_address,
            ));
        }
    }

    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn unsupported_special_purpose_register_move_error(
    execution_context: &str,
    instruction_word: u32,
    current_instruction_address: u32,
) -> DolrusError {
    DolrusError::new(format!(
        "{execution_context} only supports fixed-point exception register, count-register, link-register, and save-restore register 0/1 special-purpose register moves today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
    ))
}
