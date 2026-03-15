use emulation_arm_interpreter::{
    ThumbAddressOperationExecutionOutcome, ThumbBranchExecutionOutcome, ThumbDataProcessingExecutionOutcome, ThumbRegisterOperationExecutionOutcome,
};

use crate::{Arm7tdmiThumbBlockDataTransferExecutionOutcome, Arm7tdmiThumbExceptionExecutionOutcome, Arm7tdmiThumbLoadStoreExecutionOutcome};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiThumbOpcodeExecutionOutcome {
    DataProcessing(ThumbDataProcessingExecutionOutcome),
    RegisterOperation(ThumbRegisterOperationExecutionOutcome),
    LoadStore(Arm7tdmiThumbLoadStoreExecutionOutcome),
    AddressOperation(ThumbAddressOperationExecutionOutcome),
    BlockDataTransfer(Arm7tdmiThumbBlockDataTransferExecutionOutcome),
    Branch(ThumbBranchExecutionOutcome),
    Exception(Arm7tdmiThumbExceptionExecutionOutcome),
}

impl Arm7tdmiThumbOpcodeExecutionOutcome {
    pub const fn writes_program_counter(&self) -> bool {
        match self {
            Self::DataProcessing(_) => false,
            Self::RegisterOperation(register_operation_execution_outcome) => matches!(
                register_operation_execution_outcome,
                ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite { .. } | ThumbRegisterOperationExecutionOutcome::BranchTaken { .. }
            ),
            Self::LoadStore(_) => false,
            Self::AddressOperation(_) => false,
            Self::BlockDataTransfer(block_data_transfer_execution_outcome) => matches!(
                block_data_transfer_execution_outcome,
                Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                    loaded_program_counter: Some(_),
                    ..
                }
            ),
            Self::Branch(branch_execution_outcome) => {
                matches!(branch_execution_outcome, ThumbBranchExecutionOutcome::BranchTaken { .. })
            }
            Self::Exception(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;
    use emulation_arm_interpreter::{ThumbBranchExecutionOutcome, ThumbRegisterOperationExecutionOutcome};

    use super::Arm7tdmiThumbOpcodeExecutionOutcome;
    use crate::{Arm7tdmiThumbBlockDataTransferExecutionOutcome, Arm7tdmiThumbBlockDataTransferProgramCounterLoad, Arm7tdmiThumbExceptionExecutionOutcome};

    #[test]
    fn reports_thumb_link_register_only_writes_as_non_program_counter_writes() {
        assert!(
            !Arm7tdmiThumbOpcodeExecutionOutcome::Branch(ThumbBranchExecutionOutcome::LinkRegisterWrite {
                link_register_value: 0x0800_2000,
            })
            .writes_program_counter()
        );
    }

    #[test]
    fn reports_thumb_control_transfer_outcomes_as_program_counter_writes() {
        assert!(
            Arm7tdmiThumbOpcodeExecutionOutcome::Branch(ThumbBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Thumb,
            })
            .writes_program_counter()
        );
        assert!(
            Arm7tdmiThumbOpcodeExecutionOutcome::RegisterOperation(ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite {
                target_instruction_address: 0x0800_0200,
                target_execution_mode: ArmExecutionMode::Arm,
            },)
            .writes_program_counter()
        );
        assert!(
            Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x8100,
                base_writeback: None,
                loaded_program_counter: Some(Arm7tdmiThumbBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0300,
                    target_execution_mode: ArmExecutionMode::Thumb,
                }),
            },)
            .writes_program_counter()
        );
        assert!(
            Arm7tdmiThumbOpcodeExecutionOutcome::Exception(Arm7tdmiThumbExceptionExecutionOutcome::SoftwareInterrupt { immediate: 0xAB },)
                .writes_program_counter()
        );
    }
}
