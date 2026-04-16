use common_errors::DolrusError;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoMemoryAccess, execute_gekko_instructions};
use emulation_powerpc_interpreter::{InterpreterStepBudget, PowerPcInterpreterRunOutcome};

use crate::GameCubeMachine;

impl GekkoMemoryAccess for GameCubeMachine {
    fn read_u8(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.read_main_ram_u8(address)
    }

    fn read_u16(
        &mut self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        self.read_main_ram_u16(address)
    }

    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_main_ram_u32(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u8(address, value)
    }

    fn write_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u16(address, value)
    }

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u32(address, value)
    }
}

impl GameCubeMachine {
    /// Reads one big-endian instruction word from GameCube MEM1 for owner-visible stepped execution tracing.
    pub fn read_gekko_instruction_word_from_main_ram(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_main_ram_u32(address)
    }

    /// Executes Gekko instructions by fetching big-endian instruction words from GameCube MEM1.
    pub fn execute_gekko_instructions_from_main_ram(
        &mut self,
        execution_state: &mut GekkoExecutionState,
        maximum_instruction_count: u64,
    ) -> Result<PowerPcInterpreterRunOutcome, DolrusError> {
        execute_gekko_instructions(execution_state, InterpreterStepBudget::new(maximum_instruction_count), self)
    }
}
