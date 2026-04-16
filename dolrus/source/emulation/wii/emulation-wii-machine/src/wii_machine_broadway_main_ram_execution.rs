use common_errors::DolrusError;
use emulation_powerpc_broadway::{BroadwayExecutionState, BroadwayMemoryAccess, execute_broadway_instructions};
use emulation_powerpc_interpreter::{InterpreterStepBudget, PowerPcInterpreterRunOutcome};

use crate::WiiMachine;

impl BroadwayMemoryAccess for WiiMachine {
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

impl WiiMachine {
    /// Reads one big-endian instruction word from Wii MEM1 for owner-visible stepped execution tracing.
    pub fn read_broadway_instruction_word_from_main_ram(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_main_ram_u32(address)
    }

    /// Executes Broadway instructions by fetching big-endian instruction words from Wii MEM1.
    pub fn execute_broadway_instructions_from_main_ram(
        &mut self,
        execution_state: &mut BroadwayExecutionState,
        maximum_instruction_count: u64,
    ) -> Result<PowerPcInterpreterRunOutcome, DolrusError> {
        execute_broadway_instructions(execution_state, InterpreterStepBudget::new(maximum_instruction_count), self)
    }
}
