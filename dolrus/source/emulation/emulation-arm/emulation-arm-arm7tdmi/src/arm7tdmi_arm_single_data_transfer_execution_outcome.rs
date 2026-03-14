#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmSingleDataTransferExecutionOutcome {
    ConditionFailed,
    Store,
    StoreWithWriteback {
        base_register_index: usize,
        value: u32,
    },
    LoadRegister {
        register_index: usize,
        value: u32,
    },
    LoadRegisterWithWriteback {
        register_index: usize,
        value: u32,
        base_register_index: usize,
        base_value: u32,
    },
    LoadProgramCounter {
        target_instruction_address: u32,
    },
    LoadProgramCounterWithWriteback {
        target_instruction_address: u32,
        base_register_index: usize,
        base_value: u32,
    },
}
