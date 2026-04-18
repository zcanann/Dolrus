use common_errors::DolrusError;
use emulation_powerpc_core::PowerPcPrivilegeLevel;

use crate::{PowerPcProgramExceptionExecutionState, execute_privileged_instruction_program_exception};

pub trait PowerPcSegmentRegisterMoveExecutionState {
    fn segment_register_value(
        &self,
        segment_register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn set_segment_register_value(
        &mut self,
        segment_register_index: usize,
        segment_register_value: u32,
    ) -> Result<(), DolrusError>;

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError>;
}

pub fn execute_move_from_segment_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    target_register_index: usize,
    segment_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSegmentRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let segment_register_value = execution_state.segment_register_value(segment_register_index)?;
    execution_state.set_general_purpose_register_value(target_register_index, segment_register_value)?;
    PowerPcProgramExceptionExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_from_indexed_segment_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    target_register_index: usize,
    segment_register_selector_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSegmentRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let segment_register_selector = execution_state.general_purpose_register_value(segment_register_selector_register_index)?;
    let segment_register_index = ((segment_register_selector >> 28) & 0xF) as usize;
    let segment_register_value = execution_state.segment_register_value(segment_register_index)?;
    execution_state.set_general_purpose_register_value(target_register_index, segment_register_value)?;
    PowerPcProgramExceptionExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_to_segment_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    source_register_index: usize,
    segment_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSegmentRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    execution_state.set_segment_register_value(segment_register_index, source_register_value)?;
    PowerPcProgramExceptionExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_to_indexed_segment_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    source_register_index: usize,
    segment_register_selector_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSegmentRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let segment_register_selector = execution_state.general_purpose_register_value(segment_register_selector_register_index)?;
    let segment_register_index = ((segment_register_selector >> 28) & 0xF) as usize;
    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    execution_state.set_segment_register_value(segment_register_index, source_register_value)?;
    PowerPcProgramExceptionExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::{
        PowerPcSegmentRegisterMoveExecutionState, execute_move_from_indexed_segment_register, execute_move_from_segment_register,
        execute_move_to_indexed_segment_register, execute_move_to_segment_register,
    };
    use crate::PowerPcProgramExceptionExecutionState;

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        machine_state_register: MachineStateRegister,
        general_purpose_registers: [u32; 32],
        segment_registers: [u32; 16],
        srr0: u32,
        srr1: u32,
        program_counter: u32,
    }

    impl Default for TestExecutionState {
        fn default() -> Self {
            Self {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                general_purpose_registers: [0; 32],
                segment_registers: [0; 16],
                srr0: 0,
                srr1: 0,
                program_counter: 0x8000_3100,
            }
        }
    }

    impl PowerPcProgramExceptionExecutionState for TestExecutionState {
        fn machine_state_register_value(&self) -> MachineStateRegister {
            self.machine_state_register
        }

        fn set_srr0_value(
            &mut self,
            srr0: u32,
        ) {
            self.srr0 = srr0;
        }

        fn set_srr1_value(
            &mut self,
            srr1: u32,
        ) {
            self.srr1 = srr1;
        }

        fn set_machine_state_register_value(
            &mut self,
            machine_state_register: MachineStateRegister,
        ) {
            self.machine_state_register = machine_state_register;
        }

        fn set_program_counter_value(
            &mut self,
            program_counter: u32,
        ) {
            self.program_counter = program_counter;
        }
    }

    impl PowerPcSegmentRegisterMoveExecutionState for TestExecutionState {
        fn segment_register_value(
            &self,
            segment_register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.segment_registers
                .get(segment_register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid segment register index {segment_register_index}")))
        }

        fn general_purpose_register_value(
            &self,
            register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.general_purpose_registers
                .get(register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid general-purpose register index {register_index}")))
        }

        fn set_segment_register_value(
            &mut self,
            segment_register_index: usize,
            segment_register_value: u32,
        ) -> Result<(), DolrusError> {
            let destination_register = self
                .segment_registers
                .get_mut(segment_register_index)
                .ok_or_else(|| DolrusError::new(format!("invalid segment register index {segment_register_index}")))?;
            *destination_register = segment_register_value;
            Ok(())
        }

        fn set_general_purpose_register_value(
            &mut self,
            register_index: usize,
            register_value: u32,
        ) -> Result<(), DolrusError> {
            let destination_register = self
                .general_purpose_registers
                .get_mut(register_index)
                .ok_or_else(|| DolrusError::new(format!("invalid general-purpose register index {register_index}")))?;
            *destination_register = register_value;
            Ok(())
        }
    }

    #[test]
    fn move_from_and_to_segment_registers_use_modeled_storage() {
        let mut execution_state = TestExecutionState::default();
        execution_state.segment_registers[5] = 0x8123_4567;
        execution_state.general_purpose_registers[4] = 0x9000_0005;

        execute_move_from_segment_register(&mut execution_state, 0x8000_3100, 12, 5).unwrap();
        execute_move_to_segment_register(&mut execution_state, 0x8000_3104, 4, 10).unwrap();

        assert_eq!(execution_state.general_purpose_registers[12], 0x8123_4567);
        assert_eq!(execution_state.segment_registers[10], 0x9000_0005);
        assert_eq!(execution_state.program_counter, 0x8000_3108);
    }

    #[test]
    fn indexed_segment_register_moves_use_the_high_nibble_of_the_index_register() {
        let mut execution_state = TestExecutionState::default();
        execution_state.segment_registers[10] = 0x1234_000A;
        execution_state.general_purpose_registers[7] = 0xA123_4567;
        execution_state.general_purpose_registers[8] = 0x9000_0002;
        execution_state.general_purpose_registers[9] = 0x2000_0000;

        execute_move_from_indexed_segment_register(&mut execution_state, 0x8000_3100, 12, 7).unwrap();
        execute_move_to_indexed_segment_register(&mut execution_state, 0x8000_3104, 8, 9).unwrap();

        assert_eq!(execution_state.general_purpose_registers[12], 0x1234_000A);
        assert_eq!(execution_state.segment_registers[2], 0x9000_0002);
        assert_eq!(execution_state.program_counter, 0x8000_3108);
    }

    #[test]
    fn move_from_segment_register_takes_program_exception_in_user_mode() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
            segment_registers: {
                let mut segment_registers = [0; 16];
                segment_registers[3] = 0x8123_4567;
                segment_registers
            },
            ..TestExecutionState::default()
        };

        execute_move_from_segment_register(&mut execution_state, 0x8000_3100, 12, 3).unwrap();

        assert_eq!(execution_state.srr0, 0x8000_3100);
        assert_eq!(execution_state.srr1, 0x4000);
        assert_eq!(execution_state.general_purpose_registers[12], 0);
        assert_eq!(execution_state.segment_registers[3], 0x8123_4567);
        assert_eq!(
            execution_state.machine_state_register,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
        );
    }

    #[test]
    fn move_to_indexed_segment_register_takes_program_exception_in_user_mode() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false),
            general_purpose_registers: {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[4] = 0x9000_0004;
                general_purpose_registers[5] = 0x2000_0000;
                general_purpose_registers
            },
            ..TestExecutionState::default()
        };
        execution_state.segment_registers[2] = 0xCAFE_BABE;

        execute_move_to_indexed_segment_register(&mut execution_state, 0x8000_3100, 4, 5).unwrap();

        assert_eq!(execution_state.srr0, 0x8000_3100);
        assert_eq!(execution_state.srr1, 0x4020);
        assert_eq!(execution_state.segment_registers[2], 0xCAFE_BABE);
        assert_eq!(
            execution_state.machine_state_register,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
        );
    }
}
