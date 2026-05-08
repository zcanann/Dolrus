use super::arm7tdmi_decode_cache::DecodedHandlerKind;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPerformanceHandlerKind;

pub(super) const fn performance_handler_kind(handler_kind: DecodedHandlerKind) -> GbaMachineArm7tdmiPerformanceHandlerKind {
    match handler_kind {
        DecodedHandlerKind::Unknown => GbaMachineArm7tdmiPerformanceHandlerKind::Unknown,
        DecodedHandlerKind::ArmBranch => GbaMachineArm7tdmiPerformanceHandlerKind::ArmBranch,
        DecodedHandlerKind::ArmProgramStatusTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmProgramStatusTransfer,
        DecodedHandlerKind::ArmSingleDataSwap => GbaMachineArm7tdmiPerformanceHandlerKind::ArmSingleDataSwap,
        DecodedHandlerKind::ArmHalfwordSignedDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmHalfwordSignedDataTransfer,
        DecodedHandlerKind::ArmMultiply => GbaMachineArm7tdmiPerformanceHandlerKind::ArmMultiply,
        DecodedHandlerKind::ArmBlockDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmBlockDataTransfer,
        DecodedHandlerKind::ArmSingleDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmSingleDataTransfer,
        DecodedHandlerKind::ArmException => GbaMachineArm7tdmiPerformanceHandlerKind::ArmException,
        DecodedHandlerKind::ArmDataProcessingRegister => GbaMachineArm7tdmiPerformanceHandlerKind::ArmDataProcessingRegister,
        DecodedHandlerKind::ArmDataProcessingImmediate => GbaMachineArm7tdmiPerformanceHandlerKind::ArmDataProcessingImmediate,
        DecodedHandlerKind::ThumbDataProcessing => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbDataProcessing,
        DecodedHandlerKind::ThumbRegisterOperation => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbRegisterOperation,
        DecodedHandlerKind::ThumbLoadStore => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbLoadStore,
        DecodedHandlerKind::ThumbAddressOperation => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbAddressOperation,
        DecodedHandlerKind::ThumbBlockDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbBlockDataTransfer,
        DecodedHandlerKind::ThumbBranch => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbBranch,
        DecodedHandlerKind::ThumbException => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbException,
    }
}
