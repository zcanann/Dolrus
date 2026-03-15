use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiThumbBlockDataTransferExecutionOutcome,
    Arm7tdmiThumbOpcodeExecutionOutcome,
};
use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiInstructionExecutionOutcome {
    Arm(Arm7tdmiArmOpcodeExecutionOutcome),
    Thumb(Arm7tdmiThumbOpcodeExecutionOutcome),
}

impl GbaMachineArm7tdmiInstructionExecutionOutcome {
    pub const fn writes_program_counter(&self) -> bool {
        match self {
            Self::Arm(execution_outcome) => execution_outcome.writes_program_counter(),
            Self::Thumb(execution_outcome) => execution_outcome.writes_program_counter(),
        }
    }

    pub const fn requires_data_access_fetch_penalty(&self) -> bool {
        match self {
            Self::Arm(execution_outcome) => matches!(
                execution_outcome,
                Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(_)
                    | Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(_)
                    | Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
                        Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple { .. } | Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple { .. },
                    )
            ),
            Self::Thumb(execution_outcome) => matches!(
                execution_outcome,
                Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(_)
                    | Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
                        Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple { .. }
                            | Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple { .. },
                    )
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiInstructionStep {
    cycle_count: u32,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
}

impl GbaMachineArm7tdmiInstructionStep {
    pub const fn new(
        cycle_count: u32,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
    ) -> Self {
        Self {
            cycle_count,
            execution_mode,
            instruction_address,
            opcode_bits,
            execution_outcome,
        }
    }

    pub(crate) const fn cycle_count(&self) -> u32 {
        self.cycle_count
    }

    #[cfg(test)]
    pub const fn execution_mode(&self) -> ArmExecutionMode {
        self.execution_mode
    }

    #[cfg(test)]
    pub const fn instruction_address(&self) -> u32 {
        self.instruction_address
    }

    #[cfg(test)]
    pub const fn opcode_bits(&self) -> u32 {
        self.opcode_bits
    }

    #[cfg(test)]
    pub const fn execution_outcome(&self) -> GbaMachineArm7tdmiInstructionExecutionOutcome {
        self.execution_outcome
    }
}
