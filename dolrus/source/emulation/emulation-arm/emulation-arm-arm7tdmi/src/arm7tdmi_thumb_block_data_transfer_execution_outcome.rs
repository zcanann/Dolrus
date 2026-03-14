use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arm7tdmiThumbBlockDataTransferBaseWriteback {
    pub register_index: usize,
    pub value: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arm7tdmiThumbBlockDataTransferProgramCounterLoad {
    pub target_instruction_address: u32,
    pub target_execution_mode: ArmExecutionMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiThumbBlockDataTransferExecutionOutcome {
    StoreMultiple {
        register_list: u16,
        base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback,
    },
    LoadMultiple {
        register_list: u16,
        base_writeback: Option<Arm7tdmiThumbBlockDataTransferBaseWriteback>,
        loaded_program_counter: Option<Arm7tdmiThumbBlockDataTransferProgramCounterLoad>,
    },
}
