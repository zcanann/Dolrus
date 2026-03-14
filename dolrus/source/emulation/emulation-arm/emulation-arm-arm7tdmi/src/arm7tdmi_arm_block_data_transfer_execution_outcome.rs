use emulation_arm_core::{ArmExecutionMode, ArmProgramStatusRegister};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arm7tdmiArmBlockDataTransferBaseWriteback {
    pub register_index: usize,
    pub value: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arm7tdmiArmBlockDataTransferProgramCounterLoad {
    pub target_instruction_address: u32,
    pub target_execution_mode: ArmExecutionMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmBlockDataTransferExecutionOutcome {
    ConditionFailed,
    StoreMultiple {
        register_list: u16,
        base_writeback: Option<Arm7tdmiArmBlockDataTransferBaseWriteback>,
        used_user_register_bank: bool,
    },
    LoadMultiple {
        register_list: u16,
        base_writeback: Option<Arm7tdmiArmBlockDataTransferBaseWriteback>,
        used_user_register_bank: bool,
        restored_program_status_register: Option<ArmProgramStatusRegister>,
        loaded_program_counter: Option<Arm7tdmiArmBlockDataTransferProgramCounterLoad>,
    },
}
