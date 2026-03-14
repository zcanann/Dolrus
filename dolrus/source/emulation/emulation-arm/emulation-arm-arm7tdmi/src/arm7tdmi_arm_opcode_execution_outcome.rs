use emulation_arm_interpreter::{
    ArmBranchExecutionOutcome, ArmDataProcessingExecutionOutcome, ArmMultiplyExecutionOutcome, ArmProgramStatusTransferExecutionOutcome,
};

use crate::{
    Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmExceptionExecutionOutcome, Arm7tdmiArmLoadStoreExecutionOutcome,
    Arm7tdmiArmSingleDataSwapExecutionOutcome,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmOpcodeExecutionOutcome {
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
