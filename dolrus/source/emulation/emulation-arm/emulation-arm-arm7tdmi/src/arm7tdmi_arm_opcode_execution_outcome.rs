use emulation_arm_interpreter::{
    ArmBranchExecutionOutcome, ArmDataProcessingExecutionOutcome, ArmMultiplyExecutionOutcome, ArmProgramStatusTransferExecutionOutcome,
};

use crate::{
    Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmExceptionExecutionOutcome, Arm7tdmiArmLoadStoreExecutionOutcome,
    Arm7tdmiArmSingleDataSwapExecutionOutcome,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmOpcodeExecutionOutcome {
    ConditionFailed,
    Branch(ArmBranchExecutionOutcome),
    ProgramStatusTransfer(ArmProgramStatusTransferExecutionOutcome),
    SingleDataSwap(Arm7tdmiArmSingleDataSwapExecutionOutcome),
    HalfwordSignedDataTransfer(Arm7tdmiArmLoadStoreExecutionOutcome),
    Multiply(ArmMultiplyExecutionOutcome),
    BlockDataTransfer(Arm7tdmiArmBlockDataTransferExecutionOutcome),
    SingleDataTransfer(Arm7tdmiArmLoadStoreExecutionOutcome),
    Exception(Arm7tdmiArmExceptionExecutionOutcome),
    DataProcessingRegister(ArmDataProcessingExecutionOutcome),
    DataProcessingImmediate(ArmDataProcessingExecutionOutcome),
}

impl Arm7tdmiArmOpcodeExecutionOutcome {
    pub const fn writes_program_counter(&self) -> bool {
        match self {
            Self::ConditionFailed => false,
            Self::Branch(branch_execution_outcome) => {
                matches!(branch_execution_outcome, ArmBranchExecutionOutcome::BranchTaken { .. })
            }
            Self::ProgramStatusTransfer(_) => false,
            Self::SingleDataSwap(_) => false,
            Self::HalfwordSignedDataTransfer(load_store_execution_outcome) | Self::SingleDataTransfer(load_store_execution_outcome) => matches!(
                load_store_execution_outcome,
                Arm7tdmiArmLoadStoreExecutionOutcome::LoadProgramCounter { .. } | Arm7tdmiArmLoadStoreExecutionOutcome::LoadProgramCounterWithWriteback { .. }
            ),
            Self::Multiply(_) => false,
            Self::BlockDataTransfer(block_data_transfer_execution_outcome) => matches!(
                block_data_transfer_execution_outcome,
                Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                    loaded_program_counter: Some(_),
                    ..
                }
            ),
            Self::Exception(exception_execution_outcome) => !matches!(exception_execution_outcome, Arm7tdmiArmExceptionExecutionOutcome::ConditionFailed),
            Self::DataProcessingRegister(data_processing_execution_outcome) | Self::DataProcessingImmediate(data_processing_execution_outcome) => {
                matches!(data_processing_execution_outcome, ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ArmExecutionMode, ArmProgramStatusRegister};
    use emulation_arm_interpreter::{ArmBranchExecutionOutcome, ArmDataProcessingExecutionOutcome};

    use super::Arm7tdmiArmOpcodeExecutionOutcome;
    use crate::{
        Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmBlockDataTransferProgramCounterLoad, Arm7tdmiArmExceptionExecutionOutcome,
        Arm7tdmiArmLoadStoreExecutionOutcome,
    };

    #[test]
    fn reports_condition_failures_as_non_program_counter_writes() {
        assert!(!Arm7tdmiArmOpcodeExecutionOutcome::ConditionFailed.writes_program_counter());
        assert!(!Arm7tdmiArmOpcodeExecutionOutcome::Branch(ArmBranchExecutionOutcome::ConditionFailed).writes_program_counter());
    }

    #[test]
    fn reports_arm_control_transfer_outcomes_as_program_counter_writes() {
        assert!(
            Arm7tdmiArmOpcodeExecutionOutcome::Branch(ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Arm,
            })
            .writes_program_counter()
        );
        assert!(
            Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(Arm7tdmiArmLoadStoreExecutionOutcome::LoadProgramCounter {
                target_instruction_address: 0x0800_0100,
            },)
            .writes_program_counter()
        );
        assert!(
            Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x8001,
                base_writeback: None,
                used_user_register_bank: false,
                restored_program_status_register: Some(ArmProgramStatusRegister::from_bits(0x0000_001F)),
                loaded_program_counter: Some(Arm7tdmiArmBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0200,
                    target_execution_mode: ArmExecutionMode::Thumb,
                }),
            },)
            .writes_program_counter()
        );
        assert!(
            Arm7tdmiArmOpcodeExecutionOutcome::Exception(Arm7tdmiArmExceptionExecutionOutcome::SoftwareInterrupt { immediate: 0x12_3456 },)
                .writes_program_counter()
        );
        assert!(
            Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingImmediate(ArmDataProcessingExecutionOutcome::ProgramCounterWrite {
                target_instruction_address: 0x0800_0300,
                target_execution_mode: ArmExecutionMode::Arm,
            },)
            .writes_program_counter()
        );
    }

    #[test]
    fn reports_non_control_transfer_outcomes_as_non_program_counter_writes() {
        assert!(
            !Arm7tdmiArmOpcodeExecutionOutcome::ProgramStatusTransfer(
                emulation_arm_interpreter::ArmProgramStatusTransferExecutionOutcome::CurrentProgramStatusRegisterWrite {
                    value: ArmProgramStatusRegister::from_bits(0x0000_001F),
                },
            )
            .writes_program_counter()
        );
        assert!(
            !Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingRegister(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x1234_5678,
            },)
            .writes_program_counter()
        );
    }
}
