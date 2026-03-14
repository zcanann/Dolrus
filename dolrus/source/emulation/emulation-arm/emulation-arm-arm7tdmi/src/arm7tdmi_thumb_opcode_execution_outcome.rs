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
