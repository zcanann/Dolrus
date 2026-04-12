use common_errors::DolrusError;
use emulation_powerpc_interpreter::{InterpreterStepBudget, InterpreterStopReason, PowerPcInterpreterRunOutcome};

use crate::BroadwayExecutionState;

const POWERPC_PRIMARY_OPCODE_ADDI: u32 = 14;
const POWERPC_PRIMARY_OPCODE_ADDIS: u32 = 15;
const POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE: u32 = 18;
const POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER: u32 = 19;
const POWERPC_PRIMARY_OPCODE_ORI: u32 = 24;
const POWERPC_PRIMARY_OPCODE_ORIS: u32 = 25;
const POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE: u32 = 16;
const POWERPC_UNCONDITIONAL_BRANCH_OPTIONS: u32 = 20;

pub fn execute_broadway_instructions<InstructionReader>(
    execution_state: &mut BroadwayExecutionState,
    step_budget: InterpreterStepBudget,
    mut instruction_reader: InstructionReader,
) -> Result<PowerPcInterpreterRunOutcome, DolrusError>
where
    InstructionReader: FnMut(u32) -> Result<u32, DolrusError>,
{
    let mut executed_instruction_count = 0;
    while executed_instruction_count < step_budget.instruction_count() {
        let current_instruction_address = execution_state.program_counter();
        let instruction_word = instruction_reader(current_instruction_address)?;
        execute_broadway_instruction_word(execution_state, current_instruction_address, instruction_word)?;
        executed_instruction_count += 1;
    }

    Ok(PowerPcInterpreterRunOutcome::new(
        executed_instruction_count,
        InterpreterStopReason::BudgetExhausted,
    ))
}

fn execute_broadway_instruction_word(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let primary_opcode = instruction_word >> 26;
    match primary_opcode {
        POWERPC_PRIMARY_OPCODE_ADDI => execute_add_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_ADDIS => execute_add_immediate_shifted(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE => execute_branch_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER => {
            execute_branch_conditional_to_register(execution_state, current_instruction_address, instruction_word)
        }
        POWERPC_PRIMARY_OPCODE_ORI => execute_or_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_ORIS => execute_or_immediate_shifted(execution_state, current_instruction_address, instruction_word),
        _ => Err(DolrusError::new(format!(
            "broadway interpreter does not yet implement opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        ))),
    }
}

fn execute_add_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let destination_register_index = decode_destination_register_index(instruction_word);
    let base_register_index = decode_base_register_index(instruction_word);
    let immediate_value = decode_signed_immediate(instruction_word) as u32;
    let base_register_value = if base_register_index == 0 {
        0
    } else {
        execution_state.general_purpose_register(base_register_index)?
    };

    execution_state.set_general_purpose_register(destination_register_index, base_register_value.wrapping_add(immediate_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_add_immediate_shifted(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let destination_register_index = decode_destination_register_index(instruction_word);
    let base_register_index = decode_base_register_index(instruction_word);
    let immediate_value = ((decode_signed_immediate(instruction_word) as u32) << 16) as u32;
    let base_register_value = if base_register_index == 0 {
        0
    } else {
        execution_state.general_purpose_register(base_register_index)?
    };

    execution_state.set_general_purpose_register(destination_register_index, base_register_value.wrapping_add(immediate_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_branch_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let next_instruction_address = current_instruction_address.wrapping_add(4);
    if instruction_word & 1 != 0 {
        execution_state.set_link_register(next_instruction_address);
    }

    let branch_target_offset = decode_branch_immediate_offset(instruction_word);
    let branch_target_address = if instruction_word & 0x2 != 0 {
        branch_target_offset as u32
    } else {
        current_instruction_address.wrapping_add_signed(branch_target_offset)
    };
    execution_state.set_program_counter(branch_target_address);
    Ok(())
}

fn execute_branch_conditional_to_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let secondary_opcode = (instruction_word >> 1) & 0x3FF;
    if secondary_opcode != POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE {
        return Err(DolrusError::new(format!(
            "broadway interpreter does not yet implement register branch opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let branch_options = (instruction_word >> 21) & 0x1F;
    let branch_condition_bit_index = (instruction_word >> 16) & 0x1F;
    if branch_options != POWERPC_UNCONDITIONAL_BRANCH_OPTIONS || branch_condition_bit_index != 0 {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports unconditional branch-to-link instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let branch_target_address = execution_state.link_register() & !0x3;
    let next_instruction_address = current_instruction_address.wrapping_add(4);
    if instruction_word & 1 != 0 {
        execution_state.set_link_register(next_instruction_address);
    }
    execution_state.set_program_counter(branch_target_address);
    Ok(())
}

fn execute_or_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let source_register_index = decode_source_register_index(instruction_word);
    let destination_register_index = decode_base_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let immediate_value = instruction_word & 0xFFFF;

    execution_state.set_general_purpose_register(destination_register_index, source_register_value | immediate_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_or_immediate_shifted(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let source_register_index = decode_source_register_index(instruction_word);
    let destination_register_index = decode_base_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let immediate_value = (instruction_word & 0xFFFF) << 16;

    execution_state.set_general_purpose_register(destination_register_index, source_register_value | immediate_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn decode_destination_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

fn decode_source_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

fn decode_base_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 16) & 0x1F) as usize
}

fn decode_signed_immediate(instruction_word: u32) -> i32 {
    (instruction_word as i16) as i32
}

fn decode_branch_immediate_offset(instruction_word: u32) -> i32 {
    ((instruction_word & 0x03FF_FFFC) as i32) << 6 >> 6
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};
    use emulation_powerpc_interpreter::{InterpreterStepBudget, InterpreterStopReason, PowerPcInterpreterRunOutcome};

    use crate::{BroadwayExecutionState, execute_broadway_instructions};

    #[test]
    fn exhausts_the_budget_without_touching_state_when_zero_instructions_are_requested() {
        let original_execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0x8000_3200,
            0x8000_3100,
        );
        let mut execution_state = original_execution_state.clone();

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(0), |_address| {
            Err(DolrusError::new("instruction fetch should not run"))
        })
        .unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(0, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state, original_execution_state);
    }

    #[test]
    fn executes_relative_branch_immediate_and_records_link_register_when_requested() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), |_address| {
            Ok(encode_branch_immediate_instruction(0x20, false, true))
        })
        .unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.program_counter(), 0x8000_3120);
        assert_eq!(execution_state.link_register(), 0x8000_3104);
    }

    #[test]
    fn executes_add_immediate_with_zero_base_and_signed_immediates() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), |_address| {
            Ok(encode_add_immediate_instruction(5, 0, -4))
        })
        .unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0xFFFF_FFFC);
        assert_eq!(execution_state.program_counter(), 0x8000_3104);
        assert_eq!(execution_state.link_register(), 0);
    }

    #[test]
    fn executes_addis_ori_and_oris_sequences_while_advancing_the_program_counter() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(5), |address| {
            Ok(match address {
                0x8000_3100 => encode_addis_instruction(1, 0, 0x816F_u16 as i16),
                0x8000_3104 => encode_or_immediate_instruction(1, 1, 0xFFF0),
                0x8000_3108 => encode_add_immediate_instruction(3, 1, 0x10),
                0x8000_310C => encode_or_immediate_shifted_instruction(3, 4, 0x0001),
                0x8000_3110 => encode_or_immediate_instruction(4, 4, 0x2345),
                unexpected_address => panic!("unexpected instruction fetch at 0x{unexpected_address:08X}"),
            })
        })
        .unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(5, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8170_0000);
        assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8171_2345);
        assert_eq!(execution_state.program_counter(), 0x8000_3114);
        assert_eq!(execution_state.link_register(), 0);
    }

    #[test]
    fn executes_absolute_branch_immediate_targets() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), |_address| {
            Ok(encode_branch_immediate_instruction(0x0000_1240, true, false))
        })
        .unwrap();

        assert_eq!(execution_state.program_counter(), 0x0000_1240);
        assert_eq!(execution_state.link_register(), 0);
    }

    #[test]
    fn executes_unconditional_branch_to_link_register_and_clears_the_alignment_bits() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0x8123_4567,
            0x8000_3100,
        );

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), |_address| Ok(0x4E80_0020)).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.program_counter(), 0x8123_4564);
        assert_eq!(execution_state.link_register(), 0x8123_4567);
    }

    #[test]
    fn rejects_conditional_branch_to_link_until_condition_register_support_exists() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0x8123_4560,
            0x8000_3100,
        );

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), |_address| Ok(0x4C82_0020)).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter only supports unconditional branch-to-link instructions today but received opcode 0x4C820020 at 0x80003100"
        );
    }

    #[test]
    fn rejects_unsupported_opcodes_with_the_current_instruction_address() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), |_address| Ok(0x1011_1213)).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter does not yet implement opcode 0x10111213 at 0x80003100"
        );
    }

    fn encode_branch_immediate_instruction(
        branch_target_offset: i32,
        absolute_addressing: bool,
        link: bool,
    ) -> u32 {
        assert_eq!(branch_target_offset & 0x3, 0);

        (super::POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE << 26)
            | ((branch_target_offset as u32) & 0x03FF_FFFC)
            | (u32::from(absolute_addressing) << 1)
            | u32::from(link)
    }

    fn encode_add_immediate_instruction(
        destination_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ADDI << 26) | (destination_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_addis_instruction(
        destination_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ADDIS << 26) | (destination_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_or_immediate_instruction(
        source_register_index: u32,
        destination_register_index: u32,
        immediate_value: u16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ORI << 26) | (source_register_index << 21) | (destination_register_index << 16) | u32::from(immediate_value)
    }

    fn encode_or_immediate_shifted_instruction(
        source_register_index: u32,
        destination_register_index: u32,
        immediate_value: u16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ORIS << 26) | (source_register_index << 21) | (destination_register_index << 16) | u32::from(immediate_value)
    }
}
