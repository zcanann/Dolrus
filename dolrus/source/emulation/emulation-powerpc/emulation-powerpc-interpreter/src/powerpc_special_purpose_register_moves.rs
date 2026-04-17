use common_errors::DolrusError;
use emulation_powerpc_core::{PowerPcFixedPointExceptionRegister, PowerPcPrivilegeLevel};

use crate::{PowerPcProgramExceptionExecutionState, execute_privileged_instruction_program_exception};

pub const POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 1;
pub const POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 8;
pub const POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 9;
pub const POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 22;
pub const POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 272;
pub const POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 273;
pub const POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 274;
pub const POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 275;
pub const POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 26;
pub const POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 27;
pub const POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 284;
pub const POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 285;

pub trait PowerPcSpecialPurposeRegisterMoveExecutionState {
    fn special_purpose_register_move_context(&self) -> &'static str;

    fn fixed_point_exception_register_value(&self) -> PowerPcFixedPointExceptionRegister;

    fn count_register_value(&self) -> u32;

    fn decrementer_value(&self) -> u32;

    fn link_register_value(&self) -> u32;

    fn srr0_value(&self) -> u32;

    fn srr1_value(&self) -> u32;

    fn time_base_value(&self) -> u64;

    fn sprg_register_value(
        &self,
        sprg_register_index: usize,
    ) -> Result<u32, DolrusError>;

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

    fn set_decrementer_value(
        &mut self,
        decrementer: u32,
    );

    fn set_link_register_value(
        &mut self,
        link_register: u32,
    );

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    );

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    );

    fn set_time_base_value(
        &mut self,
        time_base: u64,
    );

    fn set_sprg_register_value(
        &mut self,
        sprg_register_index: usize,
        sprg_register_value: u32,
    ) -> Result<(), DolrusError>;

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
    ExecutionState: PowerPcSpecialPurposeRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if special_purpose_register_move_requires_supervisor_privilege(special_purpose_register_index)
        && execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User
    {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let special_purpose_register_value = match special_purpose_register_index {
        POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state
            .fixed_point_exception_register_value()
            .to_powerpc_bits(),
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.count_register_value(),
        POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.decrementer_value(),
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.link_register_value(),
        POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX..=POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.sprg_register_value((special_purpose_register_index - POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX) as usize)?
        }
        POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.srr0_value(),
        POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.srr1_value(),
        POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.time_base_value() as u32,
        POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX => (execution_state.time_base_value() >> 32) as u32,
        _ => {
            return Err(unsupported_special_purpose_register_move_error(
                execution_state.special_purpose_register_move_context(),
                instruction_word,
                current_instruction_address,
            ));
        }
    };

    execution_state.set_general_purpose_register_value(target_register_index, special_purpose_register_value)?;
    PowerPcSpecialPurposeRegisterMoveExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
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
    ExecutionState: PowerPcSpecialPurposeRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if special_purpose_register_move_requires_supervisor_privilege(special_purpose_register_index)
        && execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User
    {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    match special_purpose_register_index {
        POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_fixed_point_exception_register_value(PowerPcFixedPointExceptionRegister::from_powerpc_bits(source_register_value));
        }
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_count_register_value(source_register_value),
        POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_decrementer_value(source_register_value),
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_link_register_value(source_register_value),
        POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX..=POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_sprg_register_value(
                (special_purpose_register_index - POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX) as usize,
                source_register_value,
            )?;
        }
        POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX => {
            PowerPcSpecialPurposeRegisterMoveExecutionState::set_srr0_value(execution_state, source_register_value);
        }
        POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX => {
            PowerPcSpecialPurposeRegisterMoveExecutionState::set_srr1_value(execution_state, source_register_value);
        }
        POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            let next_time_base = (execution_state.time_base_value() & 0xFFFF_FFFF_0000_0000) | u64::from(source_register_value);
            execution_state.set_time_base_value(next_time_base);
        }
        POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            let next_time_base = (u64::from(source_register_value) << 32) | (execution_state.time_base_value() & 0x0000_0000_FFFF_FFFF);
            execution_state.set_time_base_value(next_time_base);
        }
        _ => {
            return Err(unsupported_special_purpose_register_move_error(
                execution_state.special_purpose_register_move_context(),
                instruction_word,
                current_instruction_address,
            ));
        }
    }

    PowerPcSpecialPurposeRegisterMoveExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

fn unsupported_special_purpose_register_move_error(
    execution_context: &str,
    instruction_word: u32,
    current_instruction_address: u32,
) -> DolrusError {
    DolrusError::new(format!(
        "{execution_context} only supports fixed-point exception register, count-register, decrementer, link-register, SPRG0-3, SRR0/SRR1, and TBL/TBU special-purpose register moves today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
    ))
}

fn special_purpose_register_move_requires_supervisor_privilege(special_purpose_register_index: u32) -> bool {
    matches!(
        special_purpose_register_index,
        POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
    )
}
