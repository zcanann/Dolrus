use emulation_arm_arm7tdmi::{
    Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode, Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation,
    decode_arm7tdmi_thumb_block_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};
use emulation_common_effect_graph::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT, EFFECT_GRAPH_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT, EffectGraphBulkMemoryPlan,
    EffectGraphBulkMemoryPlanKind, EffectGraphEffectFootprintCompositionDecisionKind, EffectGraphPreparedEffectGroupAppendOutcome,
    EffectGraphPreparedEffectGroupAppendSummary, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupSnapshot,
};
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaControl, GbaDmaTransferTiming};

use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_bulk_execution_sink::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink;
use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_executor::GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;
use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_handoff::GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff;

pub const GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT: usize = 10;
pub const GBA_MACHINE_ARM7TDMI_BULK_MEMORY_PLAN_GUARD_FAIL_REASON_COUNT: usize = 5;
pub const GBA_MACHINE_ARM7TDMI_EFFECT_FOOTPRINT_COMPOSITION_DECISION_KIND_COUNT: usize = 4;
pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT: usize = EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT;
pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT: usize = EFFECT_GRAPH_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT;
pub const GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_SPAN_RUN_STOP_REASON_COUNT: usize = 8;
pub const GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ACCESS_WIDTH_COUNT: usize = 4;
pub const GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT: usize = 16;
pub const GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT: usize = 512;
pub const GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT: usize = 8;
pub const GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT: usize = 8;
pub const GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_STORE_FENCE_CLASS_COUNT: usize = 13;
pub const GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT: usize = 18;
pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT: usize = 9;
pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_FALLBACK_REASON_COUNT: usize = 5;
pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_RUN_LENGTH_BUCKET_COUNT: usize = 6;
pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT: usize = 10;
pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_DECISION_KIND_COUNT: usize = 3;
pub const GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_REASON_COUNT: usize = 6;
pub const GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_SOURCE_COUNT: usize = 8;
pub const GBA_MACHINE_ARM7TDMI_RUNTIME_BOUNDARY_LIVE_RECONCILE_SOURCE_COUNT: usize = 4;
pub const GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT: usize = 11;
pub const GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_REASON_COUNT: usize =
    GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT;
pub const GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_REGION_COUNT: usize =
    GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT: usize = 18;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REASON_COUNT: usize =
    GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REGION_COUNT: usize =
    GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT: usize = 13;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_IO_ADDRESS_BUCKET_COUNT: usize =
    GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT * GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT: usize = 27;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_ALIGNMENT_BUCKET_COUNT: usize = 4;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_PENDING_BUCKET_COUNT: usize = 4;
pub const GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_CONTROL_BUCKET_COUNT: usize = 14;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiPerformanceHandlerKind {
    Unknown,
    ArmBranch,
    ArmProgramStatusTransfer,
    ArmSingleDataSwap,
    ArmHalfwordSignedDataTransfer,
    ArmMultiply,
    ArmBlockDataTransfer,
    ArmSingleDataTransfer,
    ArmException,
    ArmDataProcessingRegister,
    ArmDataProcessingImmediate,
    ThumbDataProcessing,
    ThumbRegisterOperation,
    ThumbLoadStore,
    ThumbAddressOperation,
    ThumbBlockDataTransfer,
    ThumbBranch,
    ThumbException,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiPreparedEffectBlockFallbackReason {
    EmptyRun,
    PendingDma,
    SourceMismatch,
    #[allow(dead_code)]
    DecodeMiss,
    UnsupportedInstruction,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiPreparedEffectBlockEntryClass {
    #[default]
    Unknown,
    RegisterPayload,
    DirectMemory,
    BlockMemory,
    BulkFill,
    BulkCopy,
    TableInit,
    CachedFallback,
    ActiveTail,
}

impl GbaMachineArm7tdmiPreparedEffectBlockEntryClass {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT] = [
        Self::Unknown,
        Self::RegisterPayload,
        Self::DirectMemory,
        Self::BlockMemory,
        Self::BulkFill,
        Self::BulkCopy,
        Self::TableInit,
        Self::CachedFallback,
        Self::ActiveTail,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::RegisterPayload => 1,
            Self::DirectMemory => 2,
            Self::BlockMemory => 3,
            Self::BulkFill => 4,
            Self::BulkCopy => 5,
            Self::TableInit => 6,
            Self::CachedFallback => 7,
            Self::ActiveTail => 8,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::RegisterPayload => "register_payload",
            Self::DirectMemory => "direct_memory",
            Self::BlockMemory => "block_memory",
            Self::BulkFill => "bulk_fill",
            Self::BulkCopy => "bulk_copy",
            Self::TableInit => "table_init",
            Self::CachedFallback => "cached_fallback",
            Self::ActiveTail => "active_tail",
        }
    }
}

pub const GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_LABELS: [&str; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT] = [
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BulkFill.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BulkCopy.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::TableInit.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback.label(),
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::ActiveTail.label(),
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason {
    #[default]
    EmptyPlan,
    PayloadMemberCountMismatch,
    MissingLoweredOperands,
    UnsupportedAccessWidth,
    InvalidTransferShape,
    MissingCopyDataRegister,
    UnsupportedNoopMember,
    TransferByteCountMismatch,
    UnavailableFillSurface,
    UnavailableCopySurface,
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT] = [
        Self::EmptyPlan,
        Self::PayloadMemberCountMismatch,
        Self::MissingLoweredOperands,
        Self::UnsupportedAccessWidth,
        Self::InvalidTransferShape,
        Self::MissingCopyDataRegister,
        Self::UnsupportedNoopMember,
        Self::TransferByteCountMismatch,
        Self::UnavailableFillSurface,
        Self::UnavailableCopySurface,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::EmptyPlan => 0,
            Self::PayloadMemberCountMismatch => 1,
            Self::MissingLoweredOperands => 2,
            Self::UnsupportedAccessWidth => 3,
            Self::InvalidTransferShape => 4,
            Self::MissingCopyDataRegister => 5,
            Self::UnsupportedNoopMember => 6,
            Self::TransferByteCountMismatch => 7,
            Self::UnavailableFillSurface => 8,
            Self::UnavailableCopySurface => 9,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::EmptyPlan => "empty_plan",
            Self::PayloadMemberCountMismatch => "payload_member_count_mismatch",
            Self::MissingLoweredOperands => "missing_lowered_operands",
            Self::UnsupportedAccessWidth => "unsupported_access_width",
            Self::InvalidTransferShape => "invalid_transfer_shape",
            Self::MissingCopyDataRegister => "missing_copy_data_register",
            Self::UnsupportedNoopMember => "unsupported_noop_member",
            Self::TransferByteCountMismatch => "transfer_byte_count_mismatch",
            Self::UnavailableFillSurface => "unavailable_fill_surface",
            Self::UnavailableCopySurface => "unavailable_copy_surface",
        }
    }
}

impl GbaMachineArm7tdmiPreparedEffectBlockFallbackReason {
    const fn counter_index(self) -> usize {
        match self {
            Self::EmptyRun => 0,
            Self::PendingDma => 1,
            Self::SourceMismatch => 2,
            Self::DecodeMiss => 3,
            Self::UnsupportedInstruction => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiPreparedEffectBlockRunLengthBucket {
    One,
    Two,
    ThreeToFour,
    FiveToEight,
    NineToSixteen,
    SeventeenPlus,
}

impl GbaMachineArm7tdmiPreparedEffectBlockRunLengthBucket {
    const fn index(self) -> usize {
        match self {
            Self::One => 0,
            Self::Two => 1,
            Self::ThreeToFour => 2,
            Self::FiveToEight => 3,
            Self::NineToSixteen => 4,
            Self::SeventeenPlus => 5,
        }
    }

    const fn from_instruction_count(instruction_count: u64) -> Self {
        match instruction_count {
            0 | 1 => Self::One,
            2 => Self::Two,
            3 | 4 => Self::ThreeToFour,
            5..=8 => Self::FiveToEight,
            9..=16 => Self::NineToSixteen,
            _ => Self::SeventeenPlus,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource {
    Ppu,
    Audio,
    Timer,
    Serial,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason {
    UnsupportedRegisterMask,
    MissingAddressRegister,
    MissingDataRegister,
    RegisterReadFailed,
    AddressRangeOverflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiRejectedProofRuntimeFlushSource {
    Unknown,
    InstructionRuntime,
    BatchedInstructionRuntime,
    RuntimeSafeTailRun,
    IrqEntryDeadline,
    LowPowerIrqEntryDeadline,
    AudioMmioOverrun,
    AudioMmioReplaySegment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiRejectedProofRuntimeFlushReason {
    Unknown,
    EventlessLiveMismatch,
    ExactBoundaryPrefixMismatch,
    InnerBoundaryPrefixMismatch,
    NonCarriableSchedulerBoundary,
    ProofDoesNotCoverSpan,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiDirectSafeSpanRunStopReason {
    NotStopped,
    CycleBudget,
    OpBudget,
    RuntimeFlushAfterRead,
    PostInstructionDma,
    TailEnded,
    SpanUnavailable,
    SpanBlocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket {
    Unknown,
    NonIo,
    Display,
    Sound,
    Dma,
    Timer,
    Serial,
    Keypad,
    Interrupt,
    Waitcnt,
    Halt,
    InternalMemoryControl,
    OtherIo,
}

impl GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT] = [
        Self::Unknown,
        Self::NonIo,
        Self::Display,
        Self::Sound,
        Self::Dma,
        Self::Timer,
        Self::Serial,
        Self::Keypad,
        Self::Interrupt,
        Self::Waitcnt,
        Self::Halt,
        Self::InternalMemoryControl,
        Self::OtherIo,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::NonIo => 1,
            Self::Display => 2,
            Self::Sound => 3,
            Self::Dma => 4,
            Self::Timer => 5,
            Self::Serial => 6,
            Self::Keypad => 7,
            Self::Interrupt => 8,
            Self::Waitcnt => 9,
            Self::Halt => 10,
            Self::InternalMemoryControl => 11,
            Self::OtherIo => 12,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NonIo => "non_io",
            Self::Display => "display",
            Self::Sound => "sound",
            Self::Dma => "dma",
            Self::Timer => "timer",
            Self::Serial => "serial",
            Self::Keypad => "keypad",
            Self::Interrupt => "interrupt",
            Self::Waitcnt => "waitcnt",
            Self::Halt => "halt",
            Self::InternalMemoryControl => "internal_memory_control",
            Self::OtherIo => "other_io",
        }
    }

    const fn from_address(address: Option<u32>) -> Self {
        let Some(address) = address else {
            return Self::Unknown;
        };
        if address >> 24 != 0x04 {
            return Self::NonIo;
        }
        match address & 0x0000_FFFF {
            0x0000..=0x005F => Self::Display,
            0x0060..=0x00AF => Self::Sound,
            0x00B0..=0x00DF => Self::Dma,
            0x0100..=0x010F => Self::Timer,
            0x0120..=0x012F => Self::Serial,
            0x0130..=0x0133 => Self::Keypad,
            0x0200..=0x0203 | 0x0208..=0x020B => Self::Interrupt,
            0x0204..=0x0205 => Self::Waitcnt,
            0x0300..=0x0301 => Self::Halt,
            0x0800..=0x0803 => Self::InternalMemoryControl,
            _ => Self::OtherIo,
        }
    }
}

impl GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_BULK_MEMORY_PLAN_GUARD_FAIL_REASON_COUNT] = [
        Self::UnsupportedRegisterMask,
        Self::MissingAddressRegister,
        Self::MissingDataRegister,
        Self::RegisterReadFailed,
        Self::AddressRangeOverflow,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::UnsupportedRegisterMask => 0,
            Self::MissingAddressRegister => 1,
            Self::MissingDataRegister => 2,
            Self::RegisterReadFailed => 3,
            Self::AddressRangeOverflow => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::UnsupportedRegisterMask => "unsupported_register_mask",
            Self::MissingAddressRegister => "missing_address_register",
            Self::MissingDataRegister => "missing_data_register",
            Self::RegisterReadFailed => "register_read_failed",
            Self::AddressRangeOverflow => "address_range_overflow",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket {
    Unknown,
    NonDma,
    Dma0SourceLow,
    Dma0SourceHigh,
    Dma0DestinationLow,
    Dma0DestinationHigh,
    Dma0Count,
    Dma0Control,
    Dma1SourceLow,
    Dma1SourceHigh,
    Dma1DestinationLow,
    Dma1DestinationHigh,
    Dma1Count,
    Dma1Control,
    Dma2SourceLow,
    Dma2SourceHigh,
    Dma2DestinationLow,
    Dma2DestinationHigh,
    Dma2Count,
    Dma2Control,
    Dma3SourceLow,
    Dma3SourceHigh,
    Dma3DestinationLow,
    Dma3DestinationHigh,
    Dma3Count,
    Dma3Control,
    OtherDma,
}

impl GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT] = [
        Self::Unknown,
        Self::NonDma,
        Self::Dma0SourceLow,
        Self::Dma0SourceHigh,
        Self::Dma0DestinationLow,
        Self::Dma0DestinationHigh,
        Self::Dma0Count,
        Self::Dma0Control,
        Self::Dma1SourceLow,
        Self::Dma1SourceHigh,
        Self::Dma1DestinationLow,
        Self::Dma1DestinationHigh,
        Self::Dma1Count,
        Self::Dma1Control,
        Self::Dma2SourceLow,
        Self::Dma2SourceHigh,
        Self::Dma2DestinationLow,
        Self::Dma2DestinationHigh,
        Self::Dma2Count,
        Self::Dma2Control,
        Self::Dma3SourceLow,
        Self::Dma3SourceHigh,
        Self::Dma3DestinationLow,
        Self::Dma3DestinationHigh,
        Self::Dma3Count,
        Self::Dma3Control,
        Self::OtherDma,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::NonDma => 1,
            Self::Dma0SourceLow => 2,
            Self::Dma0SourceHigh => 3,
            Self::Dma0DestinationLow => 4,
            Self::Dma0DestinationHigh => 5,
            Self::Dma0Count => 6,
            Self::Dma0Control => 7,
            Self::Dma1SourceLow => 8,
            Self::Dma1SourceHigh => 9,
            Self::Dma1DestinationLow => 10,
            Self::Dma1DestinationHigh => 11,
            Self::Dma1Count => 12,
            Self::Dma1Control => 13,
            Self::Dma2SourceLow => 14,
            Self::Dma2SourceHigh => 15,
            Self::Dma2DestinationLow => 16,
            Self::Dma2DestinationHigh => 17,
            Self::Dma2Count => 18,
            Self::Dma2Control => 19,
            Self::Dma3SourceLow => 20,
            Self::Dma3SourceHigh => 21,
            Self::Dma3DestinationLow => 22,
            Self::Dma3DestinationHigh => 23,
            Self::Dma3Count => 24,
            Self::Dma3Control => 25,
            Self::OtherDma => 26,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NonDma => "non_dma",
            Self::Dma0SourceLow => "dma0_source_low",
            Self::Dma0SourceHigh => "dma0_source_high",
            Self::Dma0DestinationLow => "dma0_destination_low",
            Self::Dma0DestinationHigh => "dma0_destination_high",
            Self::Dma0Count => "dma0_count",
            Self::Dma0Control => "dma0_control",
            Self::Dma1SourceLow => "dma1_source_low",
            Self::Dma1SourceHigh => "dma1_source_high",
            Self::Dma1DestinationLow => "dma1_destination_low",
            Self::Dma1DestinationHigh => "dma1_destination_high",
            Self::Dma1Count => "dma1_count",
            Self::Dma1Control => "dma1_control",
            Self::Dma2SourceLow => "dma2_source_low",
            Self::Dma2SourceHigh => "dma2_source_high",
            Self::Dma2DestinationLow => "dma2_destination_low",
            Self::Dma2DestinationHigh => "dma2_destination_high",
            Self::Dma2Count => "dma2_count",
            Self::Dma2Control => "dma2_control",
            Self::Dma3SourceLow => "dma3_source_low",
            Self::Dma3SourceHigh => "dma3_source_high",
            Self::Dma3DestinationLow => "dma3_destination_low",
            Self::Dma3DestinationHigh => "dma3_destination_high",
            Self::Dma3Count => "dma3_count",
            Self::Dma3Control => "dma3_control",
            Self::OtherDma => "other_dma",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket {
    Unknown,
    NonDma,
    Aligned,
    Unaligned,
}

impl GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_ALIGNMENT_BUCKET_COUNT] = [Self::Unknown, Self::NonDma, Self::Aligned, Self::Unaligned];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::NonDma => 1,
            Self::Aligned => 2,
            Self::Unaligned => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NonDma => "non_dma",
            Self::Aligned => "aligned",
            Self::Unaligned => "unaligned",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket {
    Unknown,
    NonDma,
    NoPendingDma,
    PendingDma,
}

impl GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_PENDING_BUCKET_COUNT] = [
        Self::Unknown,
        Self::NonDma,
        Self::NoPendingDma,
        Self::PendingDma,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::NonDma => 1,
            Self::NoPendingDma => 2,
            Self::PendingDma => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NonDma => "non_dma",
            Self::NoPendingDma => "no_pending_dma",
            Self::PendingDma => "pending_dma",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket {
    Unknown,
    NonDma,
    NotControlWrite,
    DisabledNoPending,
    DisabledPending,
    ImmediateNoPending,
    ImmediatePending,
    VBlankNoPending,
    VBlankPending,
    HBlankNoPending,
    HBlankPending,
    SpecialNoPending,
    SpecialPending,
    Other,
}

impl GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_CONTROL_BUCKET_COUNT] = [
        Self::Unknown,
        Self::NonDma,
        Self::NotControlWrite,
        Self::DisabledNoPending,
        Self::DisabledPending,
        Self::ImmediateNoPending,
        Self::ImmediatePending,
        Self::VBlankNoPending,
        Self::VBlankPending,
        Self::HBlankNoPending,
        Self::HBlankPending,
        Self::SpecialNoPending,
        Self::SpecialPending,
        Self::Other,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::NonDma => 1,
            Self::NotControlWrite => 2,
            Self::DisabledNoPending => 3,
            Self::DisabledPending => 4,
            Self::ImmediateNoPending => 5,
            Self::ImmediatePending => 6,
            Self::VBlankNoPending => 7,
            Self::VBlankPending => 8,
            Self::HBlankNoPending => 9,
            Self::HBlankPending => 10,
            Self::SpecialNoPending => 11,
            Self::SpecialPending => 12,
            Self::Other => 13,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NonDma => "non_dma",
            Self::NotControlWrite => "not_control_write",
            Self::DisabledNoPending => "disabled_no_pending",
            Self::DisabledPending => "disabled_pending",
            Self::ImmediateNoPending => "immediate_no_pending",
            Self::ImmediatePending => "immediate_pending",
            Self::VBlankNoPending => "vblank_no_pending",
            Self::VBlankPending => "vblank_pending",
            Self::HBlankNoPending => "hblank_no_pending",
            Self::HBlankPending => "hblank_pending",
            Self::SpecialNoPending => "special_no_pending",
            Self::SpecialPending => "special_pending",
            Self::Other => "other",
        }
    }
}

impl GbaMachineArm7tdmiRejectedProofRuntimeFlushReason {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_REASON_COUNT] = [
        Self::Unknown,
        Self::EventlessLiveMismatch,
        Self::ExactBoundaryPrefixMismatch,
        Self::InnerBoundaryPrefixMismatch,
        Self::NonCarriableSchedulerBoundary,
        Self::ProofDoesNotCoverSpan,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::EventlessLiveMismatch => 1,
            Self::ExactBoundaryPrefixMismatch => 2,
            Self::InnerBoundaryPrefixMismatch => 3,
            Self::NonCarriableSchedulerBoundary => 4,
            Self::ProofDoesNotCoverSpan => 5,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::EventlessLiveMismatch => "eventless_live_mismatch",
            Self::ExactBoundaryPrefixMismatch => "exact_boundary_prefix_mismatch",
            Self::InnerBoundaryPrefixMismatch => "inner_boundary_prefix_mismatch",
            Self::NonCarriableSchedulerBoundary => "non_carriable_scheduler_boundary",
            Self::ProofDoesNotCoverSpan => "proof_does_not_cover_span",
        }
    }
}

impl GbaMachineArm7tdmiDirectSafeSpanRunStopReason {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_SPAN_RUN_STOP_REASON_COUNT] = [
        Self::NotStopped,
        Self::CycleBudget,
        Self::OpBudget,
        Self::RuntimeFlushAfterRead,
        Self::PostInstructionDma,
        Self::TailEnded,
        Self::SpanUnavailable,
        Self::SpanBlocked,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::NotStopped => 0,
            Self::CycleBudget => 1,
            Self::OpBudget => 2,
            Self::RuntimeFlushAfterRead => 3,
            Self::PostInstructionDma => 4,
            Self::TailEnded => 5,
            Self::SpanUnavailable => 6,
            Self::SpanBlocked => 7,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::NotStopped => "not_stopped",
            Self::CycleBudget => "cycle_budget",
            Self::OpBudget => "op_budget",
            Self::RuntimeFlushAfterRead => "runtime_flush_after_read",
            Self::PostInstructionDma => "post_instruction_dma",
            Self::TailEnded => "tail_ended",
            Self::SpanUnavailable => "span_unavailable",
            Self::SpanBlocked => "span_blocked",
        }
    }
}

impl GbaMachineArm7tdmiRejectedProofRuntimeFlushSource {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_SOURCE_COUNT] = [
        Self::Unknown,
        Self::InstructionRuntime,
        Self::BatchedInstructionRuntime,
        Self::RuntimeSafeTailRun,
        Self::IrqEntryDeadline,
        Self::LowPowerIrqEntryDeadline,
        Self::AudioMmioOverrun,
        Self::AudioMmioReplaySegment,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::InstructionRuntime => 1,
            Self::BatchedInstructionRuntime => 2,
            Self::RuntimeSafeTailRun => 3,
            Self::IrqEntryDeadline => 4,
            Self::LowPowerIrqEntryDeadline => 5,
            Self::AudioMmioOverrun => 6,
            Self::AudioMmioReplaySegment => 7,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::InstructionRuntime => "instruction_runtime",
            Self::BatchedInstructionRuntime => "batched_instruction_runtime",
            Self::RuntimeSafeTailRun => "runtime_safe_tail_run",
            Self::IrqEntryDeadline => "irq_entry_deadline",
            Self::LowPowerIrqEntryDeadline => "low_power_irq_entry_deadline",
            Self::AudioMmioOverrun => "audio_mmio_overrun",
            Self::AudioMmioReplaySegment => "audio_mmio_replay_segment",
        }
    }
}

impl GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_RUNTIME_BOUNDARY_LIVE_RECONCILE_SOURCE_COUNT] = [Self::Ppu, Self::Audio, Self::Timer, Self::Serial];

    pub const fn index(self) -> usize {
        match self {
            Self::Ppu => 0,
            Self::Audio => 1,
            Self::Timer => 2,
            Self::Serial => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Ppu => "ppu",
            Self::Audio => "audio",
            Self::Timer => "timer",
            Self::Serial => "serial",
        }
    }
}

impl GbaMachineArm7tdmiPerformanceHandlerKind {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT] = [
        Self::Unknown,
        Self::ArmBranch,
        Self::ArmProgramStatusTransfer,
        Self::ArmSingleDataSwap,
        Self::ArmHalfwordSignedDataTransfer,
        Self::ArmMultiply,
        Self::ArmBlockDataTransfer,
        Self::ArmSingleDataTransfer,
        Self::ArmException,
        Self::ArmDataProcessingRegister,
        Self::ArmDataProcessingImmediate,
        Self::ThumbDataProcessing,
        Self::ThumbRegisterOperation,
        Self::ThumbLoadStore,
        Self::ThumbAddressOperation,
        Self::ThumbBlockDataTransfer,
        Self::ThumbBranch,
        Self::ThumbException,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::ArmBranch => 1,
            Self::ArmProgramStatusTransfer => 2,
            Self::ArmSingleDataSwap => 3,
            Self::ArmHalfwordSignedDataTransfer => 4,
            Self::ArmMultiply => 5,
            Self::ArmBlockDataTransfer => 6,
            Self::ArmSingleDataTransfer => 7,
            Self::ArmException => 8,
            Self::ArmDataProcessingRegister => 9,
            Self::ArmDataProcessingImmediate => 10,
            Self::ThumbDataProcessing => 11,
            Self::ThumbRegisterOperation => 12,
            Self::ThumbLoadStore => 13,
            Self::ThumbAddressOperation => 14,
            Self::ThumbBlockDataTransfer => 15,
            Self::ThumbBranch => 16,
            Self::ThumbException => 17,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::ArmBranch => "arm_branch",
            Self::ArmProgramStatusTransfer => "arm_program_status_transfer",
            Self::ArmSingleDataSwap => "arm_single_data_swap",
            Self::ArmHalfwordSignedDataTransfer => "arm_halfword_signed_data_transfer",
            Self::ArmMultiply => "arm_multiply",
            Self::ArmBlockDataTransfer => "arm_block_data_transfer",
            Self::ArmSingleDataTransfer => "arm_single_data_transfer",
            Self::ArmException => "arm_exception",
            Self::ArmDataProcessingRegister => "arm_data_processing_register",
            Self::ArmDataProcessingImmediate => "arm_data_processing_immediate",
            Self::ThumbDataProcessing => "thumb_data_processing",
            Self::ThumbRegisterOperation => "thumb_register_operation",
            Self::ThumbLoadStore => "thumb_load_store",
            Self::ThumbAddressOperation => "thumb_address_operation",
            Self::ThumbBlockDataTransfer => "thumb_block_data_transfer",
            Self::ThumbBranch => "thumb_branch",
            Self::ThumbException => "thumb_exception",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiThumbBlockDataTransferShape {
    Unknown,
    LoadMultipleWritebackNoProgramCounter,
    LoadMultipleBaseInListNoProgramCounter,
    LoadMultipleProgramCounter,
    EmptyLoadProgramCounter,
    StoreMultipleNoProgramCounter,
    EmptyStoreProgramCounter,
    PushNoLinkRegister,
    PushLinkRegister,
    PopNoProgramCounter,
    PopProgramCounter,
}

impl GbaMachineArm7tdmiThumbBlockDataTransferShape {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT] = [
        Self::Unknown,
        Self::LoadMultipleWritebackNoProgramCounter,
        Self::LoadMultipleBaseInListNoProgramCounter,
        Self::LoadMultipleProgramCounter,
        Self::EmptyLoadProgramCounter,
        Self::StoreMultipleNoProgramCounter,
        Self::EmptyStoreProgramCounter,
        Self::PushNoLinkRegister,
        Self::PushLinkRegister,
        Self::PopNoProgramCounter,
        Self::PopProgramCounter,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::LoadMultipleWritebackNoProgramCounter => 1,
            Self::LoadMultipleBaseInListNoProgramCounter => 2,
            Self::LoadMultipleProgramCounter => 3,
            Self::EmptyLoadProgramCounter => 4,
            Self::StoreMultipleNoProgramCounter => 5,
            Self::EmptyStoreProgramCounter => 6,
            Self::PushNoLinkRegister => 7,
            Self::PushLinkRegister => 8,
            Self::PopNoProgramCounter => 9,
            Self::PopProgramCounter => 10,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::LoadMultipleWritebackNoProgramCounter => "load_multiple_writeback_no_pc",
            Self::LoadMultipleBaseInListNoProgramCounter => "load_multiple_base_in_list_no_pc",
            Self::LoadMultipleProgramCounter => "load_multiple_pc",
            Self::EmptyLoadProgramCounter => "empty_load_pc",
            Self::StoreMultipleNoProgramCounter => "store_multiple_no_pc",
            Self::EmptyStoreProgramCounter => "empty_store_pc",
            Self::PushNoLinkRegister => "push_no_lr",
            Self::PushLinkRegister => "push_lr",
            Self::PopNoProgramCounter => "pop_no_pc",
            Self::PopProgramCounter => "pop_pc",
        }
    }

    pub fn from_opcode_bits(raw_opcode_bits: u16) -> Self {
        match decode_arm7tdmi_thumb_block_data_transfer_opcode(raw_opcode_bits) {
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: true,
                pre_index: false,
            }) => {
                if register_list == 0 || register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0 {
                    Self::PopProgramCounter
                } else {
                    Self::PopNoProgramCounter
                }
            }
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: false,
                pre_index: true,
            }) => {
                if register_list == 0 {
                    Self::EmptyStoreProgramCounter
                } else if register_list & (1 << ARM_LINK_REGISTER_INDEX) != 0 {
                    Self::PushLinkRegister
                } else {
                    Self::PushNoLinkRegister
                }
            }
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                ..
            }) => {
                if register_list == 0 {
                    Self::EmptyLoadProgramCounter
                } else if register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0 {
                    Self::LoadMultipleProgramCounter
                } else if register_list & (1 << base_register_index) != 0 {
                    Self::LoadMultipleBaseInListNoProgramCounter
                } else {
                    Self::LoadMultipleWritebackNoProgramCounter
                }
            }
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Store { register_list, .. }) => {
                if register_list == 0 {
                    Self::EmptyStoreProgramCounter
                } else {
                    Self::StoreMultipleNoProgramCounter
                }
            }
            None => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiThumbLoadStoreShape {
    Unknown,
    LiteralLoadWord,
    ImmediateLoadWord,
    ImmediateLoadByte,
    ImmediateLoadHalfword,
    ImmediateLoadSignedByte,
    ImmediateLoadSignedHalfword,
    ImmediateStoreWord,
    ImmediateStoreByte,
    ImmediateStoreHalfword,
    RegisterLoadWord,
    RegisterLoadByte,
    RegisterLoadHalfword,
    RegisterLoadSignedByte,
    RegisterLoadSignedHalfword,
    RegisterStoreWord,
    RegisterStoreByte,
    RegisterStoreHalfword,
}

impl GbaMachineArm7tdmiThumbLoadStoreShape {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT] = [
        Self::Unknown,
        Self::LiteralLoadWord,
        Self::ImmediateLoadWord,
        Self::ImmediateLoadByte,
        Self::ImmediateLoadHalfword,
        Self::ImmediateLoadSignedByte,
        Self::ImmediateLoadSignedHalfword,
        Self::ImmediateStoreWord,
        Self::ImmediateStoreByte,
        Self::ImmediateStoreHalfword,
        Self::RegisterLoadWord,
        Self::RegisterLoadByte,
        Self::RegisterLoadHalfword,
        Self::RegisterLoadSignedByte,
        Self::RegisterLoadSignedHalfword,
        Self::RegisterStoreWord,
        Self::RegisterStoreByte,
        Self::RegisterStoreHalfword,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::LiteralLoadWord => 1,
            Self::ImmediateLoadWord => 2,
            Self::ImmediateLoadByte => 3,
            Self::ImmediateLoadHalfword => 4,
            Self::ImmediateLoadSignedByte => 5,
            Self::ImmediateLoadSignedHalfword => 6,
            Self::ImmediateStoreWord => 7,
            Self::ImmediateStoreByte => 8,
            Self::ImmediateStoreHalfword => 9,
            Self::RegisterLoadWord => 10,
            Self::RegisterLoadByte => 11,
            Self::RegisterLoadHalfword => 12,
            Self::RegisterLoadSignedByte => 13,
            Self::RegisterLoadSignedHalfword => 14,
            Self::RegisterStoreWord => 15,
            Self::RegisterStoreByte => 16,
            Self::RegisterStoreHalfword => 17,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::LiteralLoadWord => "literal_load_word",
            Self::ImmediateLoadWord => "immediate_load_word",
            Self::ImmediateLoadByte => "immediate_load_byte",
            Self::ImmediateLoadHalfword => "immediate_load_halfword",
            Self::ImmediateLoadSignedByte => "immediate_load_signed_byte",
            Self::ImmediateLoadSignedHalfword => "immediate_load_signed_halfword",
            Self::ImmediateStoreWord => "immediate_store_word",
            Self::ImmediateStoreByte => "immediate_store_byte",
            Self::ImmediateStoreHalfword => "immediate_store_halfword",
            Self::RegisterLoadWord => "register_load_word",
            Self::RegisterLoadByte => "register_load_byte",
            Self::RegisterLoadHalfword => "register_load_halfword",
            Self::RegisterLoadSignedByte => "register_load_signed_byte",
            Self::RegisterLoadSignedHalfword => "register_load_signed_halfword",
            Self::RegisterStoreWord => "register_store_word",
            Self::RegisterStoreByte => "register_store_byte",
            Self::RegisterStoreHalfword => "register_store_halfword",
        }
    }

    pub fn from_opcode_bits(raw_opcode_bits: u16) -> Self {
        match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
            Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. }) => Self::LiteralLoadWord,
            Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) => Self::from_immediate_operation(operation),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. }) => Self::from_register_operation(operation),
            None => Self::Unknown,
        }
    }

    const fn from_immediate_operation(operation: Arm7tdmiThumbLoadStoreOperation) -> Self {
        match operation {
            Arm7tdmiThumbLoadStoreOperation::LoadWord => Self::ImmediateLoadWord,
            Arm7tdmiThumbLoadStoreOperation::LoadByte => Self::ImmediateLoadByte,
            Arm7tdmiThumbLoadStoreOperation::LoadHalfword => Self::ImmediateLoadHalfword,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => Self::ImmediateLoadSignedByte,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => Self::ImmediateLoadSignedHalfword,
            Arm7tdmiThumbLoadStoreOperation::StoreWord => Self::ImmediateStoreWord,
            Arm7tdmiThumbLoadStoreOperation::StoreByte => Self::ImmediateStoreByte,
            Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Self::ImmediateStoreHalfword,
        }
    }

    const fn from_register_operation(operation: Arm7tdmiThumbLoadStoreOperation) -> Self {
        match operation {
            Arm7tdmiThumbLoadStoreOperation::LoadWord => Self::RegisterLoadWord,
            Arm7tdmiThumbLoadStoreOperation::LoadByte => Self::RegisterLoadByte,
            Arm7tdmiThumbLoadStoreOperation::LoadHalfword => Self::RegisterLoadHalfword,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => Self::RegisterLoadSignedByte,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => Self::RegisterLoadSignedHalfword,
            Arm7tdmiThumbLoadStoreOperation::StoreWord => Self::RegisterStoreWord,
            Arm7tdmiThumbLoadStoreOperation::StoreByte => Self::RegisterStoreByte,
            Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Self::RegisterStoreHalfword,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth {
    Unknown,
    Byte,
    Halfword,
    Word,
}

impl GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ACCESS_WIDTH_COUNT] = [Self::Unknown, Self::Byte, Self::Halfword, Self::Word];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::Byte => 1,
            Self::Halfword => 2,
            Self::Word => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Byte => "byte",
            Self::Halfword => "halfword",
            Self::Word => "word",
        }
    }

    pub const fn from_access_width(access_width: Arm7tdmiMemoryAccessWidth) -> Self {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => Self::Byte,
            Arm7tdmiMemoryAccessWidth::Halfword => Self::Halfword,
            Arm7tdmiMemoryAccessWidth::Word => Self::Word,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason {
    Unknown,
    CursorMismatch,
    DecodeMismatch,
    UnsupportedOperation,
    UnalignedAddress,
    UnsupportedRegion,
    SurfaceUnavailable,
    ConditionFailed,
}

impl GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT] = [
        Self::Unknown,
        Self::CursorMismatch,
        Self::DecodeMismatch,
        Self::UnsupportedOperation,
        Self::UnalignedAddress,
        Self::UnsupportedRegion,
        Self::SurfaceUnavailable,
        Self::ConditionFailed,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::CursorMismatch => 1,
            Self::DecodeMismatch => 2,
            Self::UnsupportedOperation => 3,
            Self::UnalignedAddress => 4,
            Self::UnsupportedRegion => 5,
            Self::SurfaceUnavailable => 6,
            Self::ConditionFailed => 7,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::CursorMismatch => "cursor_mismatch",
            Self::DecodeMismatch => "decode_mismatch",
            Self::UnsupportedOperation => "unsupported_operation",
            Self::UnalignedAddress => "unaligned_address",
            Self::UnsupportedRegion => "unsupported_region",
            Self::SurfaceUnavailable => "surface_unavailable",
            Self::ConditionFailed => "condition_failed",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind {
    Load,
    Store,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiDirectSafeMemoryPlanMissStoreFenceClass {
    Unknown,
    NonIo,
    DisplayDeadline,
    AudioReplayDeadline,
    DmaPostInstruction,
    TimerDeadline,
    SerialDeadline,
    InputRegister,
    InterruptIrqDelay,
    WaitcntTiming,
    HaltLowPower,
    InternalMemoryControl,
    OtherIo,
}

impl GbaMachineArm7tdmiDirectSafeMemoryPlanMissStoreFenceClass {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_STORE_FENCE_CLASS_COUNT] = [
        Self::Unknown,
        Self::NonIo,
        Self::DisplayDeadline,
        Self::AudioReplayDeadline,
        Self::DmaPostInstruction,
        Self::TimerDeadline,
        Self::SerialDeadline,
        Self::InputRegister,
        Self::InterruptIrqDelay,
        Self::WaitcntTiming,
        Self::HaltLowPower,
        Self::InternalMemoryControl,
        Self::OtherIo,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::NonIo => 1,
            Self::DisplayDeadline => 2,
            Self::AudioReplayDeadline => 3,
            Self::DmaPostInstruction => 4,
            Self::TimerDeadline => 5,
            Self::SerialDeadline => 6,
            Self::InputRegister => 7,
            Self::InterruptIrqDelay => 8,
            Self::WaitcntTiming => 9,
            Self::HaltLowPower => 10,
            Self::InternalMemoryControl => 11,
            Self::OtherIo => 12,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NonIo => "non_io",
            Self::DisplayDeadline => "display_deadline",
            Self::AudioReplayDeadline => "audio_replay_deadline",
            Self::DmaPostInstruction => "dma_post_instruction",
            Self::TimerDeadline => "timer_deadline",
            Self::SerialDeadline => "serial_deadline",
            Self::InputRegister => "input_register",
            Self::InterruptIrqDelay => "interrupt_irq_delay",
            Self::WaitcntTiming => "waitcnt_timing",
            Self::HaltLowPower => "halt_low_power",
            Self::InternalMemoryControl => "internal_memory_control",
            Self::OtherIo => "other_io",
        }
    }

    pub const fn from_io_address_bucket(bucket: GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket) -> Self {
        match bucket {
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Unknown => Self::Unknown,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::NonIo => Self::NonIo,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Display => Self::DisplayDeadline,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Sound => Self::AudioReplayDeadline,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Dma => Self::DmaPostInstruction,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Timer => Self::TimerDeadline,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Serial => Self::SerialDeadline,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Keypad => Self::InputRegister,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Interrupt => Self::InterruptIrqDelay,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Waitcnt => Self::WaitcntTiming,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Halt => Self::HaltLowPower,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::InternalMemoryControl => Self::InternalMemoryControl,
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::OtherIo => Self::OtherIo,
        }
    }

    pub fn from_address(address: Option<u32>) -> Self {
        Self::from_io_address_bucket(GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::from_address(address))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiBlockFallbackReason {
    DiagnosticsEnabled,
    RuntimeBudgetEmpty,
    ActiveCursorMismatch,
    ActiveCursorMissing,
    LowPowerOrIrq,
    DirectSafeMemoryPlanMissing,
    DirectSafeMemoryPlanUnsupported,
    DirectSafeMemoryPlanStale,
    RegisterOnlyRunUnavailable,
    RuntimeBoundaryDeadline,
}

impl GbaMachineArm7tdmiBlockFallbackReason {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT] = [
        Self::DiagnosticsEnabled,
        Self::RuntimeBudgetEmpty,
        Self::ActiveCursorMismatch,
        Self::ActiveCursorMissing,
        Self::LowPowerOrIrq,
        Self::DirectSafeMemoryPlanMissing,
        Self::DirectSafeMemoryPlanUnsupported,
        Self::DirectSafeMemoryPlanStale,
        Self::RegisterOnlyRunUnavailable,
        Self::RuntimeBoundaryDeadline,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::DiagnosticsEnabled => 0,
            Self::RuntimeBudgetEmpty => 1,
            Self::ActiveCursorMismatch => 2,
            Self::ActiveCursorMissing => 3,
            Self::LowPowerOrIrq => 4,
            Self::DirectSafeMemoryPlanMissing => 5,
            Self::DirectSafeMemoryPlanUnsupported => 6,
            Self::DirectSafeMemoryPlanStale => 7,
            Self::RegisterOnlyRunUnavailable => 8,
            Self::RuntimeBoundaryDeadline => 9,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DiagnosticsEnabled => "diagnostics_enabled",
            Self::RuntimeBudgetEmpty => "runtime_budget_empty",
            Self::ActiveCursorMismatch => "active_cursor_mismatch",
            Self::ActiveCursorMissing => "active_cursor_missing",
            Self::LowPowerOrIrq => "low_power_or_irq",
            Self::DirectSafeMemoryPlanMissing => "direct_safe_memory_plan_missing",
            Self::DirectSafeMemoryPlanUnsupported => "direct_safe_memory_plan_unsupported",
            Self::DirectSafeMemoryPlanStale => "direct_safe_memory_plan_stale",
            Self::RegisterOnlyRunUnavailable => "register_only_run_unavailable",
            Self::RuntimeBoundaryDeadline => "runtime_boundary_deadline",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiPerformanceCounters {
    enabled: bool,
    generic_cached_dispatch_instruction_count: u64,
    prepared_effect_block_entry_lookup_count: u64,
    prepared_effect_block_entry_hit_count: u64,
    prepared_effect_block_entry_activation_miss_count: u64,
    prepared_effect_block_entry_execution_count: u64,
    prepared_effect_block_entry_execution_instruction_count: u64,
    prepared_effect_block_entry_execution_max_instruction_count: u64,
    prepared_effect_block_entry_execution_instruction_bucket_counts: [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_RUN_LENGTH_BUCKET_COUNT],
    prepared_effect_block_entry_execution_class_counts: [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT],
    prepared_effect_block_entry_execution_class_instruction_counts: [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT],
    prepared_effect_block_payload_execution_count: u64,
    prepared_effect_block_payload_transfer_byte_count: u64,
    prepared_effect_block_payload_max_transfer_byte_count: u64,
    prepared_effect_block_payload_table_init_count: u64,
    prepared_effect_block_payload_table_init_transfer_byte_count: u64,
    prepared_effect_block_payload_fill_count: u64,
    prepared_effect_block_payload_fill_transfer_byte_count: u64,
    prepared_effect_block_payload_copy_count: u64,
    prepared_effect_block_payload_copy_transfer_byte_count: u64,
    prepared_effect_block_payload_block_transfer_count: u64,
    prepared_effect_block_payload_block_transfer_byte_count: u64,
    prepared_effect_block_payload_vector_lane_candidate_count: u64,
    prepared_effect_block_payload_vector_lane_commit_count: u64,
    prepared_effect_block_payload_vector_lane_fallback_count: u64,
    prepared_effect_block_payload_vector_lane_transfer_byte_count: u64,
    prepared_effect_block_payload_vector_lane_max_transfer_byte_count: u64,
    prepared_effect_block_entry_fallback_count: u64,
    prepared_effect_block_entry_fallback_reason_counts: [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_FALLBACK_REASON_COUNT],
    active_block_tail_generic_instruction_count: u64,
    runtime_safe_active_block_tail_generic_instruction_count: u64,
    runtime_safe_active_block_tail_stitch_count: u64,
    runtime_safe_active_block_tail_register_run_stitch_count: u64,
    runtime_safe_active_block_tail_instruction_stitch_count: u64,
    runtime_safe_active_block_tail_direct_safe_instruction_stitch_count: u64,
    runtime_safe_active_block_tail_generic_instruction_stitch_count: u64,
    runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count: u64,
    runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count: u64,
    runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_probe_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_hit_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts: [u64; GBA_MACHINE_ARM7TDMI_BULK_MEMORY_PLAN_GUARD_FAIL_REASON_COUNT],
    runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts: [u64; GBA_MACHINE_ARM7TDMI_EFFECT_FOOTPRINT_COMPOSITION_DECISION_KIND_COUNT],
    runtime_safe_active_block_tail_bulk_memory_plan_group_append_summary: EffectGraphPreparedEffectGroupAppendSummary,
    runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_max_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_parallel_candidate_transition_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_ordered_dependency_transition_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts: [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT],
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_max_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_source_instruction_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_fill_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_copy_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_transfer_byte_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_instruction_address_sum: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_noop_payload_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_unsupported_payload_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_decision_counts: [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_DECISION_KIND_COUNT],
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_fill_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_copy_member_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_source_instruction_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_transfer_byte_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts:
        [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT],
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count: u64,
    runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts:
        [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT],
    runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count: u64,
    runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count: u64,
    runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count: u64,
    runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts:
        [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT],
    runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count: u64,
    runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_runtime_safe_run_count: u64,
    runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count: u64,
    runtime_safe_active_block_tail_direct_safe_successor_prepared_count: u64,
    runtime_safe_active_block_tail_direct_safe_successor_hit_count: u64,
    runtime_safe_active_block_tail_direct_safe_successor_miss_count: u64,
    runtime_safe_active_block_tail_direct_safe_span_run_count: u64,
    runtime_safe_active_block_tail_direct_safe_span_run_instruction_count: u64,
    runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_span_run_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count: u64,
    runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count: u64,
    runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts: [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_SPAN_RUN_STOP_REASON_COUNT],
    register_only_cached_instruction_count: u64,
    register_only_cached_block_run_count: u64,
    register_only_cached_block_run_instruction_count: u64,
    direct_safe_memory_plan_instruction_count: u64,
    standard_direct_safe_preproved_memory_tail_hit_count: u64,
    standard_direct_safe_preproved_memory_tail_instruction_count: u64,
    standard_direct_safe_preproved_memory_tail_max_instruction_count: u64,
    runtime_quiet_window_query_count: u64,
    proven_eventless_runtime_flush_count: u64,
    proven_exact_boundary_runtime_flush_count: u64,
    generic_runtime_flush_count: u64,
    generic_runtime_flush_without_proof_count: u64,
    generic_runtime_flush_after_rejected_proof_count: u64,
    generic_runtime_flush_after_post_instruction_dma_count: u64,
    generic_runtime_flush_after_post_instruction_dma_with_proof_count: u64,
    generic_runtime_flush_after_post_instruction_dma_without_proof_count: u64,
    generic_runtime_flush_after_audio_replay_unsafe_count: u64,
    generic_runtime_flush_without_proof_handler_counts: [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT],
    generic_runtime_flush_after_rejected_proof_handler_counts: [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT],
    generic_runtime_flush_after_rejected_proof_reason_counts: [u64; GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_REASON_COUNT],
    generic_runtime_flush_after_rejected_proof_source_counts: [u64; GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_SOURCE_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_shape_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts:
        [[u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT]; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts:
        [[u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT]; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_ALIGNMENT_BUCKET_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_PENDING_BUCKET_COUNT],
    generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_CONTROL_BUCKET_COUNT],
    generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses:
        [u32; GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT],
    generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts:
        [u64; GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT],
    generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts:
        [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT],
    generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts:
        [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT],
    generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts:
        [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_ALIGNMENT_BUCKET_COUNT],
    generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_PENDING_BUCKET_COUNT],
    generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_CONTROL_BUCKET_COUNT],
    exact_runtime_boundary_cycle_count: u64,
    scheduler_only_runtime_boundary_count: u64,
    runtime_boundary_live_reconcile_count: u64,
    runtime_boundary_live_reconcile_source_counts: [u64; GBA_MACHINE_ARM7TDMI_RUNTIME_BOUNDARY_LIVE_RECONCILE_SOURCE_COUNT],
    decode_cache_lookup_count: u64,
    decode_cache_hit_count: u64,
    rom_decode_cache_lookup_count: u64,
    rom_decode_cache_hit_count: u64,
    shared_rom_decode_page_hit_count: u64,
    shared_rom_decode_page_publish_count: u64,
    block_cache_lookup_count: u64,
    block_cache_hit_count: u64,
    rom_block_cache_lookup_count: u64,
    rom_block_cache_hit_count: u64,
    block_compile_attempt_count: u64,
    block_compile_success_count: u64,
    block_compile_negative_count: u64,
    rom_block_compile_attempt_count: u64,
    rom_block_compile_success_count: u64,
    rom_block_compile_negative_count: u64,
    active_block_tail_cursor_lookup_count: u64,
    active_block_tail_cursor_hit_count: u64,
    fallback_reason_counts: [u64; GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT],
    direct_safe_memory_plan_missing_access_width_counts: [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ACCESS_WIDTH_COUNT],
    direct_safe_memory_plan_missing_address_region_counts: [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT],
    direct_safe_memory_plan_missing_io_address_bucket_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT],
    direct_safe_memory_plan_missing_io_halfword_address_counts: [[u64; 32]; 16],
    direct_safe_memory_plan_missing_load_io_halfword_address_counts: [[u64; 32]; 16],
    direct_safe_memory_plan_missing_store_io_halfword_address_counts: [[u64; 32]; 16],
    direct_safe_memory_plan_missing_store_fence_class_counts: [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_STORE_FENCE_CLASS_COUNT],
    direct_safe_memory_plan_missing_reason_counts: [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT],
    generic_cached_dispatch_handler_counts: [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT],
    direct_safe_memory_plan_missing_handler_counts: [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT],
    register_only_run_unavailable_handler_counts: [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT],
    generic_cached_dispatch_thumb_block_data_transfer_shape_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT],
    direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT],
    direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts:
        [[u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT]; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT],
    direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts:
        [[u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT]; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT],
    register_only_run_unavailable_thumb_block_data_transfer_shape_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT],
    generic_cached_dispatch_thumb_load_store_shape_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    direct_safe_memory_plan_missing_thumb_load_store_shape_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts:
        [[u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT]; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts:
        [[u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT]; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts:
        [[u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT]; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
    register_only_run_unavailable_thumb_load_store_shape_counts: [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT],
}

impl GbaMachineArm7tdmiPerformanceCounters {
    pub const fn enabled(self) -> bool {
        self.enabled
    }

    pub const fn generic_cached_dispatch_instruction_count(self) -> u64 {
        self.generic_cached_dispatch_instruction_count
    }

    pub const fn active_block_tail_generic_instruction_count(self) -> u64 {
        self.active_block_tail_generic_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_generic_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_generic_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_stitch_count(self) -> u64 {
        self.runtime_safe_active_block_tail_stitch_count
    }

    pub const fn runtime_safe_active_block_tail_register_run_stitch_count(self) -> u64 {
        self.runtime_safe_active_block_tail_register_run_stitch_count
    }

    pub const fn runtime_safe_active_block_tail_instruction_stitch_count(self) -> u64 {
        self.runtime_safe_active_block_tail_instruction_stitch_count
    }

    pub const fn prepared_effect_block_entry_lookup_count(self) -> u64 {
        self.prepared_effect_block_entry_lookup_count
    }

    pub const fn prepared_effect_block_entry_hit_count(self) -> u64 {
        self.prepared_effect_block_entry_hit_count
    }

    pub const fn prepared_effect_block_entry_activation_miss_count(self) -> u64 {
        self.prepared_effect_block_entry_activation_miss_count
    }

    pub const fn prepared_effect_block_entry_execution_count(self) -> u64 {
        self.prepared_effect_block_entry_execution_count
    }

    pub const fn prepared_effect_block_entry_execution_instruction_count(self) -> u64 {
        self.prepared_effect_block_entry_execution_instruction_count
    }

    pub const fn prepared_effect_block_entry_execution_max_instruction_count(self) -> u64 {
        self.prepared_effect_block_entry_execution_max_instruction_count
    }

    pub const fn prepared_effect_block_entry_execution_instruction_bucket_counts(
        &self
    ) -> &[u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_RUN_LENGTH_BUCKET_COUNT] {
        &self.prepared_effect_block_entry_execution_instruction_bucket_counts
    }

    pub const fn prepared_effect_block_entry_execution_class_counts(&self) -> &[u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT] {
        &self.prepared_effect_block_entry_execution_class_counts
    }

    pub const fn prepared_effect_block_entry_execution_class_instruction_counts(&self) -> &[u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT] {
        &self.prepared_effect_block_entry_execution_class_instruction_counts
    }

    pub const fn prepared_effect_block_payload_execution_count(self) -> u64 {
        self.prepared_effect_block_payload_execution_count
    }

    pub const fn prepared_effect_block_payload_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_transfer_byte_count
    }

    pub const fn prepared_effect_block_payload_max_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_max_transfer_byte_count
    }

    pub const fn prepared_effect_block_payload_table_init_count(self) -> u64 {
        self.prepared_effect_block_payload_table_init_count
    }

    pub const fn prepared_effect_block_payload_table_init_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_table_init_transfer_byte_count
    }

    pub const fn prepared_effect_block_payload_fill_count(self) -> u64 {
        self.prepared_effect_block_payload_fill_count
    }

    pub const fn prepared_effect_block_payload_fill_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_fill_transfer_byte_count
    }

    pub const fn prepared_effect_block_payload_copy_count(self) -> u64 {
        self.prepared_effect_block_payload_copy_count
    }

    pub const fn prepared_effect_block_payload_copy_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_copy_transfer_byte_count
    }

    pub const fn prepared_effect_block_payload_block_transfer_count(self) -> u64 {
        self.prepared_effect_block_payload_block_transfer_count
    }

    pub const fn prepared_effect_block_payload_block_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_block_transfer_byte_count
    }

    pub const fn prepared_effect_block_payload_vector_lane_candidate_count(self) -> u64 {
        self.prepared_effect_block_payload_vector_lane_candidate_count
    }

    pub const fn prepared_effect_block_payload_vector_lane_commit_count(self) -> u64 {
        self.prepared_effect_block_payload_vector_lane_commit_count
    }

    pub const fn prepared_effect_block_payload_vector_lane_fallback_count(self) -> u64 {
        self.prepared_effect_block_payload_vector_lane_fallback_count
    }

    pub const fn prepared_effect_block_payload_vector_lane_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_vector_lane_transfer_byte_count
    }

    pub const fn prepared_effect_block_payload_vector_lane_max_transfer_byte_count(self) -> u64 {
        self.prepared_effect_block_payload_vector_lane_max_transfer_byte_count
    }

    pub const fn prepared_effect_block_entry_fallback_count(self) -> u64 {
        self.prepared_effect_block_entry_fallback_count
    }

    pub const fn prepared_effect_block_entry_fallback_reason_counts(&self) -> &[u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_FALLBACK_REASON_COUNT] {
        &self.prepared_effect_block_entry_fallback_reason_counts
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_instruction_stitch_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_instruction_stitch_count
    }

    pub const fn runtime_safe_active_block_tail_generic_instruction_stitch_count(self) -> u64 {
        self.runtime_safe_active_block_tail_generic_instruction_stitch_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_probe_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_probe_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_hit_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_hit_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_BULK_MEMORY_PLAN_GUARD_FAIL_REASON_COUNT] {
        self.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_EFFECT_FOOTPRINT_COMPOSITION_DECISION_KIND_COUNT] {
        self.runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT] {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_append_summary
            .outcome_counts()
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_max_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_max_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_parallel_candidate_transition_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_parallel_candidate_transition_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_ordered_dependency_transition_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_ordered_dependency_transition_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT] {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_max_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_max_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_source_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_source_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_fill_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_fill_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_copy_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_copy_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_transfer_byte_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_transfer_byte_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_instruction_address_sum(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_instruction_address_sum
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_noop_payload_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_noop_payload_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_unsupported_payload_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_unsupported_payload_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_decision_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_DECISION_KIND_COUNT] {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_decision_counts
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_fill_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_fill_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_copy_member_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_copy_member_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_source_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_source_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_transfer_byte_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_transfer_byte_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT] {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count(self) -> u64 {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count
    }

    pub const fn runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT] {
        self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts
    }

    pub const fn runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count(self) -> u64 {
        self.runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count
    }

    pub const fn runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count(self) -> u64 {
        self.runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count
    }

    pub const fn runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count(self) -> u64 {
        self.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count
    }

    pub const fn runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT] {
        self.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts
    }

    pub const fn runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_runtime_safe_run_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_runtime_safe_run_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_successor_prepared_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_successor_prepared_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_successor_hit_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_successor_hit_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_successor_miss_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_successor_miss_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_span_run_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_span_run_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_span_run_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_span_run_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_span_run_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_span_run_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_SPAN_RUN_STOP_REASON_COUNT] {
        self.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts
    }

    pub const fn register_only_cached_instruction_count(self) -> u64 {
        self.register_only_cached_instruction_count
    }

    pub const fn register_only_cached_block_run_count(self) -> u64 {
        self.register_only_cached_block_run_count
    }

    pub const fn register_only_cached_block_run_instruction_count(self) -> u64 {
        self.register_only_cached_block_run_instruction_count
    }

    pub const fn direct_safe_memory_plan_instruction_count(self) -> u64 {
        self.direct_safe_memory_plan_instruction_count
    }

    pub const fn standard_direct_safe_preproved_memory_tail_hit_count(self) -> u64 {
        self.standard_direct_safe_preproved_memory_tail_hit_count
    }

    pub const fn standard_direct_safe_preproved_memory_tail_instruction_count(self) -> u64 {
        self.standard_direct_safe_preproved_memory_tail_instruction_count
    }

    pub const fn standard_direct_safe_preproved_memory_tail_max_instruction_count(self) -> u64 {
        self.standard_direct_safe_preproved_memory_tail_max_instruction_count
    }

    pub const fn runtime_quiet_window_query_count(self) -> u64 {
        self.runtime_quiet_window_query_count
    }

    pub const fn proven_eventless_runtime_flush_count(self) -> u64 {
        self.proven_eventless_runtime_flush_count
    }

    pub const fn proven_exact_boundary_runtime_flush_count(self) -> u64 {
        self.proven_exact_boundary_runtime_flush_count
    }

    pub const fn generic_runtime_flush_count(self) -> u64 {
        self.generic_runtime_flush_count
    }

    pub const fn generic_runtime_flush_without_proof_count(self) -> u64 {
        self.generic_runtime_flush_without_proof_count
    }

    pub const fn generic_runtime_flush_after_rejected_proof_count(self) -> u64 {
        self.generic_runtime_flush_after_rejected_proof_count
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_count(self) -> u64 {
        self.generic_runtime_flush_after_post_instruction_dma_count
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_with_proof_count(self) -> u64 {
        self.generic_runtime_flush_after_post_instruction_dma_with_proof_count
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_without_proof_count(self) -> u64 {
        self.generic_runtime_flush_after_post_instruction_dma_without_proof_count
    }

    pub const fn generic_runtime_flush_after_audio_replay_unsafe_count(self) -> u64 {
        self.generic_runtime_flush_after_audio_replay_unsafe_count
    }

    pub const fn generic_runtime_flush_without_proof_handler_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT] {
        self.generic_runtime_flush_without_proof_handler_counts
    }

    pub const fn generic_runtime_flush_after_rejected_proof_handler_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT] {
        self.generic_runtime_flush_after_rejected_proof_handler_counts
    }

    pub const fn generic_runtime_flush_after_rejected_proof_reason_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_REASON_COUNT] {
        self.generic_runtime_flush_after_rejected_proof_reason_counts
    }

    pub const fn generic_runtime_flush_after_rejected_proof_source_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_REJECTED_PROOF_RUNTIME_FLUSH_SOURCE_COUNT] {
        self.generic_runtime_flush_after_rejected_proof_source_counts
    }

    pub const fn generic_runtime_flush_without_proof_thumb_load_store_shape_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_load_store_shape_counts
    }

    pub fn generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REGION_COUNT] {
        let mut counts = [0; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REGION_COUNT];
        for (shape_index, shape_counts) in self
            .generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts
            .iter()
            .enumerate()
        {
            for (region_index, count) in shape_counts.iter().copied().enumerate() {
                counts[shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + region_index] = count;
            }
        }
        counts
    }

    pub fn generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_IO_ADDRESS_BUCKET_COUNT] {
        let mut counts = [0; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_IO_ADDRESS_BUCKET_COUNT];
        for (shape_index, shape_counts) in self
            .generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts
            .iter()
            .enumerate()
        {
            for (bucket_index, count) in shape_counts.iter().copied().enumerate() {
                counts[shape_index * GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT + bucket_index] = count;
            }
        }
        counts
    }

    pub const fn generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts
    }

    pub const fn generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts
    }

    pub const fn generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_ALIGNMENT_BUCKET_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts
    }

    pub const fn generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_PENDING_BUCKET_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts
    }

    pub const fn generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_CONTROL_BUCKET_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts
    }

    pub const fn generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses(
        self
    ) -> [u32; GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses
    }

    pub const fn generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT] {
        self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT] {
        self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_REGISTER_BUCKET_COUNT] {
        self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_ALIGNMENT_BUCKET_COUNT] {
        self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_PENDING_BUCKET_COUNT] {
        self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts
    }

    pub const fn generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_DMA_CONTROL_BUCKET_COUNT] {
        self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts
    }

    pub const fn exact_runtime_boundary_cycle_count(self) -> u64 {
        self.exact_runtime_boundary_cycle_count
    }

    pub const fn scheduler_only_runtime_boundary_count(self) -> u64 {
        self.scheduler_only_runtime_boundary_count
    }

    pub const fn runtime_boundary_live_reconcile_count(self) -> u64 {
        self.runtime_boundary_live_reconcile_count
    }

    pub const fn runtime_boundary_live_reconcile_source_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_RUNTIME_BOUNDARY_LIVE_RECONCILE_SOURCE_COUNT] {
        self.runtime_boundary_live_reconcile_source_counts
    }

    pub const fn decode_cache_lookup_count(self) -> u64 {
        self.decode_cache_lookup_count
    }

    pub const fn decode_cache_hit_count(self) -> u64 {
        self.decode_cache_hit_count
    }

    pub const fn rom_decode_cache_lookup_count(self) -> u64 {
        self.rom_decode_cache_lookup_count
    }

    pub const fn rom_decode_cache_hit_count(self) -> u64 {
        self.rom_decode_cache_hit_count
    }

    pub const fn shared_rom_decode_page_hit_count(self) -> u64 {
        self.shared_rom_decode_page_hit_count
    }

    pub const fn shared_rom_decode_page_publish_count(self) -> u64 {
        self.shared_rom_decode_page_publish_count
    }

    pub const fn block_cache_lookup_count(self) -> u64 {
        self.block_cache_lookup_count
    }

    pub const fn block_cache_hit_count(self) -> u64 {
        self.block_cache_hit_count
    }

    pub const fn rom_block_cache_lookup_count(self) -> u64 {
        self.rom_block_cache_lookup_count
    }

    pub const fn rom_block_cache_hit_count(self) -> u64 {
        self.rom_block_cache_hit_count
    }

    pub const fn block_compile_attempt_count(self) -> u64 {
        self.block_compile_attempt_count
    }

    pub const fn block_compile_success_count(self) -> u64 {
        self.block_compile_success_count
    }

    pub const fn block_compile_negative_count(self) -> u64 {
        self.block_compile_negative_count
    }

    pub const fn rom_block_compile_attempt_count(self) -> u64 {
        self.rom_block_compile_attempt_count
    }

    pub const fn rom_block_compile_success_count(self) -> u64 {
        self.rom_block_compile_success_count
    }

    pub const fn rom_block_compile_negative_count(self) -> u64 {
        self.rom_block_compile_negative_count
    }

    pub const fn active_block_tail_cursor_lookup_count(self) -> u64 {
        self.active_block_tail_cursor_lookup_count
    }

    pub const fn active_block_tail_cursor_hit_count(self) -> u64 {
        self.active_block_tail_cursor_hit_count
    }

    pub const fn fallback_reason_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT] {
        self.fallback_reason_counts
    }

    pub const fn fallback_reason_count(
        self,
        reason: GbaMachineArm7tdmiBlockFallbackReason,
    ) -> u64 {
        self.fallback_reason_counts[reason.index()]
    }

    pub const fn direct_safe_memory_plan_missing_access_width_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ACCESS_WIDTH_COUNT] {
        self.direct_safe_memory_plan_missing_access_width_counts
    }

    pub const fn direct_safe_memory_plan_missing_address_region_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT] {
        self.direct_safe_memory_plan_missing_address_region_counts
    }

    pub const fn direct_safe_memory_plan_missing_io_address_bucket_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT] {
        self.direct_safe_memory_plan_missing_io_address_bucket_counts
    }

    pub fn direct_safe_memory_plan_missing_io_halfword_address_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT] {
        flattened_io_halfword_address_counts(self.direct_safe_memory_plan_missing_io_halfword_address_counts)
    }

    pub fn direct_safe_memory_plan_missing_load_io_halfword_address_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT] {
        flattened_io_halfword_address_counts(self.direct_safe_memory_plan_missing_load_io_halfword_address_counts)
    }

    pub fn direct_safe_memory_plan_missing_store_io_halfword_address_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT] {
        flattened_io_halfword_address_counts(self.direct_safe_memory_plan_missing_store_io_halfword_address_counts)
    }

    pub const fn direct_safe_memory_plan_missing_store_fence_class_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_STORE_FENCE_CLASS_COUNT] {
        self.direct_safe_memory_plan_missing_store_fence_class_counts
    }

    pub const fn direct_safe_memory_plan_missing_reason_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT] {
        self.direct_safe_memory_plan_missing_reason_counts
    }

    pub const fn generic_cached_dispatch_handler_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT] {
        self.generic_cached_dispatch_handler_counts
    }

    pub const fn direct_safe_memory_plan_missing_handler_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT] {
        self.direct_safe_memory_plan_missing_handler_counts
    }

    pub const fn register_only_run_unavailable_handler_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_PERFORMANCE_HANDLER_KIND_COUNT] {
        self.register_only_run_unavailable_handler_counts
    }

    pub const fn generic_cached_dispatch_thumb_block_data_transfer_shape_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT] {
        self.generic_cached_dispatch_thumb_block_data_transfer_shape_counts
    }

    pub const fn direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT] {
        self.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts
    }

    pub fn direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_REASON_COUNT] {
        let mut counts = [0; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_REASON_COUNT];
        for (shape_index, shape_counts) in self
            .direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts
            .iter()
            .enumerate()
        {
            for (reason_index, count) in shape_counts.iter().copied().enumerate() {
                counts[shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT + reason_index] = count;
            }
        }
        counts
    }

    pub fn direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_REGION_COUNT] {
        let mut counts = [0; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_REGION_COUNT];
        for (shape_index, shape_counts) in self
            .direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts
            .iter()
            .enumerate()
        {
            for (region_index, count) in shape_counts.iter().copied().enumerate() {
                counts[shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + region_index] = count;
            }
        }
        counts
    }

    pub const fn register_only_run_unavailable_thumb_block_data_transfer_shape_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_BLOCK_DATA_TRANSFER_SHAPE_COUNT] {
        self.register_only_run_unavailable_thumb_block_data_transfer_shape_counts
    }

    pub const fn generic_cached_dispatch_thumb_load_store_shape_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT] {
        self.generic_cached_dispatch_thumb_load_store_shape_counts
    }

    pub const fn direct_safe_memory_plan_missing_thumb_load_store_shape_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT] {
        self.direct_safe_memory_plan_missing_thumb_load_store_shape_counts
    }

    pub fn direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REASON_COUNT] {
        let mut counts = [0; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REASON_COUNT];
        for (shape_index, shape_counts) in self
            .direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts
            .iter()
            .enumerate()
        {
            for (reason_index, count) in shape_counts.iter().copied().enumerate() {
                counts[shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT + reason_index] = count;
            }
        }
        counts
    }

    pub fn direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REGION_COUNT] {
        let mut counts = [0; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_REGION_COUNT];
        for (shape_index, shape_counts) in self
            .direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts
            .iter()
            .enumerate()
        {
            for (region_index, count) in shape_counts.iter().copied().enumerate() {
                counts[shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + region_index] = count;
            }
        }
        counts
    }

    pub fn direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts(
        self
    ) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_IO_ADDRESS_BUCKET_COUNT] {
        let mut counts = [0; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_IO_ADDRESS_BUCKET_COUNT];
        for (shape_index, shape_counts) in self
            .direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts
            .iter()
            .enumerate()
        {
            for (bucket_index, count) in shape_counts.iter().copied().enumerate() {
                counts[shape_index * GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT + bucket_index] = count;
            }
        }
        counts
    }

    pub const fn register_only_run_unavailable_thumb_load_store_shape_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_SHAPE_COUNT] {
        self.register_only_run_unavailable_thumb_load_store_shape_counts
    }

    pub(crate) fn set_enabled(
        &mut self,
        enabled: bool,
    ) {
        self.enabled = enabled;
    }

    pub(crate) fn reset_counts(&mut self) {
        let enabled = self.enabled;
        *self = Self { enabled, ..Self::default() };
    }

    pub(crate) fn set_shared_rom_decode_page_counts(
        &mut self,
        hit_count: u64,
        publish_count: u64,
    ) {
        if self.enabled {
            self.shared_rom_decode_page_hit_count = hit_count;
            self.shared_rom_decode_page_publish_count = publish_count;
        }
    }

    #[inline]
    pub(crate) fn record_generic_cached_dispatch_instruction(&mut self) {
        if self.enabled {
            self.generic_cached_dispatch_instruction_count = self.generic_cached_dispatch_instruction_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_cached_dispatch_handler(
        &mut self,
        handler_kind: GbaMachineArm7tdmiPerformanceHandlerKind,
    ) {
        if self.enabled {
            let handler_index = handler_kind.index();
            self.generic_cached_dispatch_handler_counts[handler_index] = self.generic_cached_dispatch_handler_counts[handler_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_cached_dispatch_thumb_load_store_shape(
        &mut self,
        raw_opcode_bits: u16,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(raw_opcode_bits).index();
            self.generic_cached_dispatch_thumb_load_store_shape_counts[shape_index] =
                self.generic_cached_dispatch_thumb_load_store_shape_counts[shape_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_cached_dispatch_thumb_block_data_transfer_shape(
        &mut self,
        raw_opcode_bits: u16,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(raw_opcode_bits).index();
            self.generic_cached_dispatch_thumb_block_data_transfer_shape_counts[shape_index] =
                self.generic_cached_dispatch_thumb_block_data_transfer_shape_counts[shape_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_active_block_tail_generic_instruction(&mut self) {
        if self.enabled {
            self.active_block_tail_generic_instruction_count = self
                .active_block_tail_generic_instruction_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_generic_instruction(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_generic_instruction_count = self
                .runtime_safe_active_block_tail_generic_instruction_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_register_run_stitch(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_stitch_count = self
                .runtime_safe_active_block_tail_stitch_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_register_run_stitch_count = self
                .runtime_safe_active_block_tail_register_run_stitch_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_direct_safe_instruction_stitch(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_stitch_count = self
                .runtime_safe_active_block_tail_stitch_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_instruction_stitch_count = self
                .runtime_safe_active_block_tail_instruction_stitch_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_direct_safe_instruction_stitch_count = self
                .runtime_safe_active_block_tail_direct_safe_instruction_stitch_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_generic_instruction_stitch(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_stitch_count = self
                .runtime_safe_active_block_tail_stitch_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_instruction_stitch_count = self
                .runtime_safe_active_block_tail_instruction_stitch_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_generic_instruction_stitch_count = self
                .runtime_safe_active_block_tail_generic_instruction_stitch_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(
        &mut self,
        instruction_count: u16,
    ) {
        if self.enabled && instruction_count > 1 {
            let instruction_count = u64::from(instruction_count);
            self.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count = self
                .runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count = self
                .runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count
                .saturating_add(instruction_count);
            self.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count = self
                .runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count
                .max(instruction_count);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_entry_lookup(
        &mut self,
        hit_op_count: u16,
    ) {
        if self.enabled {
            self.prepared_effect_block_entry_lookup_count = self.prepared_effect_block_entry_lookup_count.saturating_add(1);
            if hit_op_count != 0 {
                self.prepared_effect_block_entry_hit_count = self.prepared_effect_block_entry_hit_count.saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_entry_execution_with_class(
        &mut self,
        instruction_count: u32,
        entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
    ) {
        if self.enabled && instruction_count != 0 {
            let instruction_count = u64::from(instruction_count);
            self.prepared_effect_block_entry_execution_count = self
                .prepared_effect_block_entry_execution_count
                .saturating_add(1);
            self.prepared_effect_block_entry_execution_instruction_count = self
                .prepared_effect_block_entry_execution_instruction_count
                .saturating_add(instruction_count);
            self.prepared_effect_block_entry_execution_max_instruction_count = self
                .prepared_effect_block_entry_execution_max_instruction_count
                .max(instruction_count);
            let bucket = GbaMachineArm7tdmiPreparedEffectBlockRunLengthBucket::from_instruction_count(instruction_count).index();
            self.prepared_effect_block_entry_execution_instruction_bucket_counts[bucket] =
                self.prepared_effect_block_entry_execution_instruction_bucket_counts[bucket].saturating_add(1);
            let entry_class = entry_class.index();
            self.prepared_effect_block_entry_execution_class_counts[entry_class] =
                self.prepared_effect_block_entry_execution_class_counts[entry_class].saturating_add(1);
            self.prepared_effect_block_entry_execution_class_instruction_counts[entry_class] =
                self.prepared_effect_block_entry_execution_class_instruction_counts[entry_class].saturating_add(instruction_count);
        }
    }

    fn record_prepared_effect_block_payload_execution(
        &mut self,
        transfer_byte_count: u64,
    ) -> bool {
        if self.enabled && transfer_byte_count != 0 {
            self.prepared_effect_block_payload_execution_count = self
                .prepared_effect_block_payload_execution_count
                .saturating_add(1);
            self.prepared_effect_block_payload_transfer_byte_count = self
                .prepared_effect_block_payload_transfer_byte_count
                .saturating_add(transfer_byte_count);
            self.prepared_effect_block_payload_max_transfer_byte_count = self
                .prepared_effect_block_payload_max_transfer_byte_count
                .max(transfer_byte_count);
            true
        } else {
            false
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_payload_table_init_execution(
        &mut self,
        transfer_byte_count: u64,
    ) {
        if self.record_prepared_effect_block_payload_execution(transfer_byte_count) {
            self.prepared_effect_block_payload_table_init_count = self
                .prepared_effect_block_payload_table_init_count
                .saturating_add(1);
            self.prepared_effect_block_payload_table_init_transfer_byte_count = self
                .prepared_effect_block_payload_table_init_transfer_byte_count
                .saturating_add(transfer_byte_count);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_payload_fill_execution(
        &mut self,
        transfer_byte_count: u64,
    ) {
        if self.record_prepared_effect_block_payload_execution(transfer_byte_count) {
            self.prepared_effect_block_payload_fill_count = self.prepared_effect_block_payload_fill_count.saturating_add(1);
            self.prepared_effect_block_payload_fill_transfer_byte_count = self
                .prepared_effect_block_payload_fill_transfer_byte_count
                .saturating_add(transfer_byte_count);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_payload_copy_execution(
        &mut self,
        transfer_byte_count: u64,
    ) {
        if self.record_prepared_effect_block_payload_execution(transfer_byte_count) {
            self.prepared_effect_block_payload_copy_count = self.prepared_effect_block_payload_copy_count.saturating_add(1);
            self.prepared_effect_block_payload_copy_transfer_byte_count = self
                .prepared_effect_block_payload_copy_transfer_byte_count
                .saturating_add(transfer_byte_count);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_payload_block_transfer_execution(
        &mut self,
        transfer_byte_count: u64,
    ) {
        if self.record_prepared_effect_block_payload_execution(transfer_byte_count) {
            self.prepared_effect_block_payload_block_transfer_count = self
                .prepared_effect_block_payload_block_transfer_count
                .saturating_add(1);
            self.prepared_effect_block_payload_block_transfer_byte_count = self
                .prepared_effect_block_payload_block_transfer_byte_count
                .saturating_add(transfer_byte_count);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_payload_vector_lane_candidate(&mut self) {
        if self.enabled {
            self.prepared_effect_block_payload_vector_lane_candidate_count = self
                .prepared_effect_block_payload_vector_lane_candidate_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_payload_vector_lane_commit(
        &mut self,
        transfer_byte_count: u64,
    ) {
        if self.enabled {
            self.prepared_effect_block_payload_vector_lane_commit_count = self
                .prepared_effect_block_payload_vector_lane_commit_count
                .saturating_add(1);
            self.prepared_effect_block_payload_vector_lane_transfer_byte_count = self
                .prepared_effect_block_payload_vector_lane_transfer_byte_count
                .saturating_add(transfer_byte_count);
            self.prepared_effect_block_payload_vector_lane_max_transfer_byte_count = self
                .prepared_effect_block_payload_vector_lane_max_transfer_byte_count
                .max(transfer_byte_count);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_payload_vector_lane_fallback(&mut self) {
        if self.enabled {
            self.prepared_effect_block_payload_vector_lane_fallback_count = self
                .prepared_effect_block_payload_vector_lane_fallback_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_entry_fallback(&mut self) {
        if self.enabled {
            self.prepared_effect_block_entry_fallback_count = self
                .prepared_effect_block_entry_fallback_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_prepared_effect_block_entry_fallback_reason(
        &mut self,
        reason: GbaMachineArm7tdmiPreparedEffectBlockFallbackReason,
    ) {
        if self.enabled {
            self.record_prepared_effect_block_entry_fallback();
            let counter = &mut self.prepared_effect_block_entry_fallback_reason_counts[reason.counter_index()];
            *counter = counter.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_probe(
        &mut self,
        plan: EffectGraphBulkMemoryPlan,
    ) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_probe_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_probe_count
                .saturating_add(1);

            match plan.kind() {
                EffectGraphBulkMemoryPlanKind::Noop => {}
                EffectGraphBulkMemoryPlanKind::Fill => {
                    self.runtime_safe_active_block_tail_bulk_memory_plan_hit_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_hit_count
                        .saturating_add(1);
                    self.runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count
                        .saturating_add(1);
                    self.record_runtime_safe_active_block_tail_bulk_memory_plan_transfer_bytes(plan.transfer_byte_count());
                }
                EffectGraphBulkMemoryPlanKind::Copy => {
                    self.runtime_safe_active_block_tail_bulk_memory_plan_hit_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_hit_count
                        .saturating_add(1);
                    self.runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count
                        .saturating_add(1);
                    self.record_runtime_safe_active_block_tail_bulk_memory_plan_transfer_bytes(plan.transfer_byte_count());
                }
            }
        }
    }

    fn record_runtime_safe_active_block_tail_bulk_memory_plan_transfer_bytes(
        &mut self,
        transfer_byte_count: u64,
    ) {
        self.runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count = self
            .runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count
            .saturating_add(transfer_byte_count);
        self.runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count = self
            .runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count
            .max(transfer_byte_count);
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_guard_pass(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail(
        &mut self,
        reason: GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason,
    ) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts[reason.index()] =
                self.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts[reason.index()].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate(
        &mut self,
        _plan: EffectGraphBulkMemoryPlan,
        transfer_byte_count: u64,
    ) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count
                .saturating_add(transfer_byte_count);
            self.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count
                .max(transfer_byte_count);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_composition_decision(
        &mut self,
        decision_kind: EffectGraphEffectFootprintCompositionDecisionKind,
    ) {
        if self.enabled {
            let decision_kind_index = effect_footprint_composition_decision_kind_index(decision_kind);
            self.runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts[decision_kind_index] =
                self.runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts[decision_kind_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome(
        &mut self,
        append_outcome: EffectGraphPreparedEffectGroupAppendOutcome,
    ) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_append_summary
                .record_append_outcome(append_outcome);
            if !append_outcome.composition_decision().is_noop() {
                self.record_runtime_safe_active_block_tail_bulk_memory_plan_composition_decision(append_outcome.composition_decision().kind());
            }
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot(
        &mut self,
        snapshot: EffectGraphPreparedEffectGroupSnapshot,
    ) {
        if self.enabled && !snapshot.is_noop() {
            let backend_choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(snapshot);
            let backend_choice_kind_index = backend_choice.kind().count_index();
            let snapshot_member_count = u64::from(snapshot.member_count());
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts[backend_choice_kind_index] =
                self.runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts[backend_choice_kind_index].saturating_add(1);
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_member_count
                .saturating_add(snapshot_member_count);
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_max_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_max_member_count
                .max(snapshot_member_count);
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_parallel_candidate_transition_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_parallel_candidate_transition_count
                .saturating_add(u64::from(snapshot.parallel_candidate_transition_count()));
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_ordered_dependency_transition_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_ordered_dependency_transition_count
                .saturating_add(u64::from(snapshot.ordered_dependency_transition_count()));
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff(
        &mut self,
        serial_handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff,
    ) {
        if self.enabled && serial_handoff.can_execute_serially() {
            let serial_decision = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::decide_handoff(serial_handoff);
            let dispatch_summary = serial_decision.summary();
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_decision_counts[serial_decision.kind().count_ordinal()] =
                self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_decision_counts[serial_decision.kind().count_ordinal()].saturating_add(1);
            let handoff_member_count = u64::from(dispatch_summary.member_count());
            self.record_runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot(serial_handoff.snapshot());
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_member_count
                .saturating_add(handoff_member_count);
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_max_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_max_member_count
                .max(handoff_member_count);
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_source_instruction_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_source_instruction_count
                .saturating_add(u64::from(dispatch_summary.source_instruction_count()));
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_member_count
                .saturating_add(u64::from(dispatch_summary.bulk_memory_member_count()));
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_fill_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_fill_member_count
                .saturating_add(u64::from(dispatch_summary.bulk_memory_fill_member_count()));
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_copy_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_copy_member_count
                .saturating_add(u64::from(dispatch_summary.bulk_memory_copy_member_count()));
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_transfer_byte_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_transfer_byte_count
                .saturating_add(dispatch_summary.bulk_memory_transfer_byte_count());
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_instruction_address_sum = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_instruction_address_sum
                .saturating_add(dispatch_summary.bulk_memory_instruction_address_sum());
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_noop_payload_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_noop_payload_member_count
                .saturating_add(u64::from(dispatch_summary.noop_payload_member_count()));
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_unsupported_payload_member_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_unsupported_payload_member_count
                .saturating_add(u64::from(dispatch_summary.unsupported_payload_member_count()));
            if serial_decision.can_execute_bulk_memory() {
                self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count = self
                    .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count
                    .saturating_add(1);
                if let Some(bulk_execution_plan) = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::try_build_bulk_execution_plan(serial_handoff) {
                    let bulk_execution_outcome = GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink::execute_plan(bulk_execution_plan);
                    if !bulk_execution_outcome.is_completed() {
                        if bulk_execution_outcome.is_rejected() {
                            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count = self
                                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count
                                .saturating_add(1);
                            let reason_index = bulk_execution_outcome.reject_reason().index();
                            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts[reason_index] = self
                                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts[reason_index]
                                .saturating_add(1);
                        }
                        return;
                    }
                    self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count
                        .saturating_add(1);
                    self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_member_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_member_count
                        .saturating_add(u64::from(bulk_execution_outcome.member_count()));
                    self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_fill_member_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_fill_member_count
                        .saturating_add(u64::from(bulk_execution_outcome.fill_member_count()));
                    self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_copy_member_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_copy_member_count
                        .saturating_add(u64::from(bulk_execution_outcome.copy_member_count()));
                    self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_source_instruction_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_source_instruction_count
                        .saturating_add(u64::from(bulk_execution_outcome.source_instruction_count()));
                    self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_transfer_byte_count = self
                        .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_transfer_byte_count
                        .saturating_add(bulk_execution_outcome.transfer_byte_count());
                }
            }
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject(
        &mut self,
        reason: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason,
    ) {
        if self.enabled {
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count
                .saturating_add(1);
            let reason_index = reason.index();
            self.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts[reason_index] = self
                .runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts[reason_index]
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count = self
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count = self
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject(
        &mut self,
        reason: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason,
    ) {
        if self.enabled {
            self.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count = self
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count
                .saturating_add(1);
            let reason_index = reason.index();
            self.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts[reason_index] =
                self.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts[reason_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit(
        &mut self,
        instruction_count: u16,
    ) {
        if self.enabled && instruction_count != 0 {
            let instruction_count = u64::from(instruction_count);
            self.runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count = self
                .runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count = self
                .runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count
                .saturating_add(instruction_count);
            self.runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count = self
                .runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count
                .max(instruction_count);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_preproved_runtime_safe_run(
        &mut self,
        instruction_count: u32,
    ) {
        if self.enabled && instruction_count != 0 {
            let instruction_count = u64::from(instruction_count);
            self.runtime_safe_active_block_tail_preproved_runtime_safe_run_count = self
                .runtime_safe_active_block_tail_preproved_runtime_safe_run_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count = self
                .runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count
                .saturating_add(instruction_count);
            self.runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count = self
                .runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count
                .max(instruction_count);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit(
        &mut self,
        instruction_count: u16,
    ) {
        if self.enabled && instruction_count != 0 {
            let instruction_count = u64::from(instruction_count);
            self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count
                .saturating_add(instruction_count);
            self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count
                .max(instruction_count);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate(
        &mut self,
        instruction_count: u16,
    ) {
        if self.enabled && instruction_count != 0 {
            let instruction_count = u64::from(instruction_count);
            self.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count
                .saturating_add(instruction_count);
            self.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count
                .max(instruction_count);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_direct_safe_successor_prepared(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_direct_safe_successor_prepared_count = self
                .runtime_safe_active_block_tail_direct_safe_successor_prepared_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_direct_safe_successor_hit(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_direct_safe_successor_hit_count = self
                .runtime_safe_active_block_tail_direct_safe_successor_hit_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_direct_safe_successor_miss(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_direct_safe_successor_miss_count = self
                .runtime_safe_active_block_tail_direct_safe_successor_miss_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_direct_safe_span_run(
        &mut self,
        stop_reason: GbaMachineArm7tdmiDirectSafeSpanRunStopReason,
        instruction_count: u32,
    ) {
        if self.enabled {
            self.runtime_safe_active_block_tail_direct_safe_span_run_count = self
                .runtime_safe_active_block_tail_direct_safe_span_run_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_direct_safe_span_run_instruction_count = self
                .runtime_safe_active_block_tail_direct_safe_span_run_instruction_count
                .saturating_add(u64::from(instruction_count));
            self.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count = self
                .runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count
                .max(u64::from(instruction_count));
            let stop_reason_index = stop_reason.index();
            self.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts[stop_reason_index] =
                self.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts[stop_reason_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_preproved_direct_safe_span_run(
        &mut self,
        instruction_count: u32,
    ) {
        if self.enabled && instruction_count != 0 {
            self.runtime_safe_active_block_tail_preproved_direct_safe_span_run_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_span_run_count
                .saturating_add(1);
            self.runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count
                .saturating_add(u64::from(instruction_count));
            self.runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count = self
                .runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count
                .max(u64::from(instruction_count));
        }
    }

    #[inline]
    pub(crate) fn record_register_only_cached_instruction(&mut self) {
        if self.enabled {
            self.register_only_cached_instruction_count = self.register_only_cached_instruction_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_register_only_cached_block_run(
        &mut self,
        instruction_count: u32,
    ) {
        if self.enabled {
            self.register_only_cached_block_run_count = self.register_only_cached_block_run_count.saturating_add(1);
            self.register_only_cached_block_run_instruction_count = self
                .register_only_cached_block_run_instruction_count
                .saturating_add(u64::from(instruction_count));
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_instruction(&mut self) {
        if self.enabled {
            self.direct_safe_memory_plan_instruction_count = self.direct_safe_memory_plan_instruction_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_standard_direct_safe_preproved_memory_tail_hit(
        &mut self,
        instruction_count: u16,
    ) {
        if self.enabled && instruction_count != 0 {
            let instruction_count = u64::from(instruction_count);
            self.standard_direct_safe_preproved_memory_tail_hit_count = self
                .standard_direct_safe_preproved_memory_tail_hit_count
                .saturating_add(1);
            self.standard_direct_safe_preproved_memory_tail_instruction_count = self
                .standard_direct_safe_preproved_memory_tail_instruction_count
                .saturating_add(instruction_count);
            self.standard_direct_safe_preproved_memory_tail_max_instruction_count = self
                .standard_direct_safe_preproved_memory_tail_max_instruction_count
                .max(instruction_count);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_quiet_window_query(&mut self) {
        if self.enabled {
            self.runtime_quiet_window_query_count = self.runtime_quiet_window_query_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_proven_eventless_runtime_flush(&mut self) {
        if self.enabled {
            self.proven_eventless_runtime_flush_count = self.proven_eventless_runtime_flush_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_proven_exact_boundary_runtime_flush(&mut self) {
        if self.enabled {
            self.proven_exact_boundary_runtime_flush_count = self.proven_exact_boundary_runtime_flush_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush(&mut self) {
        if self.enabled {
            self.generic_runtime_flush_count = self.generic_runtime_flush_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_without_proof(&mut self) {
        if self.enabled {
            self.generic_runtime_flush_without_proof_count = self.generic_runtime_flush_without_proof_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_without_proof_handler(
        &mut self,
        handler_kind: GbaMachineArm7tdmiPerformanceHandlerKind,
    ) {
        if self.enabled {
            let handler_index = handler_kind.index();
            self.generic_runtime_flush_without_proof_handler_counts[handler_index] =
                self.generic_runtime_flush_without_proof_handler_counts[handler_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_without_proof_thumb_load_store_shape_diagnostic(
        &mut self,
        raw_opcode_bits: u16,
        address: Option<u32>,
        access_width: Option<Arm7tdmiMemoryAccessWidth>,
        stored_value: Option<u32>,
        dma_pending: bool,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(raw_opcode_bits).index();
            let region_index = direct_safe_miss_address_region_index(address);
            let io_address_bucket_index = GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::from_address(address).index();
            let effective_dma_register_index = thumb_load_store_dma_register_bucket(address).index();
            let aligned_address = match (address, access_width) {
                (Some(address), Some(access_width)) => Some(access_width.aligned_address(address)),
                _ => address,
            };
            let aligned_dma_register_index = thumb_load_store_dma_register_bucket(aligned_address).index();
            let dma_alignment_index = thumb_load_store_dma_alignment_bucket(address, access_width).index();
            let dma_pending_index = thumb_load_store_dma_pending_bucket(address, dma_pending).index();
            let dma_control_index = thumb_load_store_dma_control_bucket(address, aligned_address, access_width, stored_value, dma_pending).index();
            self.generic_runtime_flush_without_proof_thumb_load_store_shape_counts[shape_index] =
                self.generic_runtime_flush_without_proof_thumb_load_store_shape_counts[shape_index].saturating_add(1);
            self.generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts[shape_index][region_index] =
                self.generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts[shape_index][region_index].saturating_add(1);
            self.generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts[shape_index][io_address_bucket_index] = self
                .generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts[shape_index][io_address_bucket_index]
                .saturating_add(1);
            self.generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts[effective_dma_register_index] =
                self.generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts[effective_dma_register_index].saturating_add(1);
            self.generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts[aligned_dma_register_index] =
                self.generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts[aligned_dma_register_index].saturating_add(1);
            self.generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts[dma_alignment_index] =
                self.generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts[dma_alignment_index].saturating_add(1);
            self.generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts[dma_pending_index] =
                self.generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts[dma_pending_index].saturating_add(1);
            self.generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts[dma_control_index] =
                self.generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts[dma_control_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc(
        &mut self,
        instruction_address: u32,
    ) {
        if !self.enabled {
            return;
        }

        for sample_index in 0..GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT {
            if self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[sample_index] != 0
                && self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses[sample_index] == instruction_address
            {
                self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[sample_index] =
                    self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[sample_index].saturating_add(1);
                return;
            }
        }

        for sample_index in 0..GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT {
            if self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[sample_index] == 0 {
                self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses[sample_index] = instruction_address;
                self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[sample_index] = 1;
                return;
            }
        }

        let mut smallest_sample_index = 0usize;
        let mut smallest_sample_count = self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[0];
        for sample_index in 1..GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT {
            let sample_count = self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[sample_index];
            if sample_count < smallest_sample_count {
                smallest_sample_count = sample_count;
                smallest_sample_index = sample_index;
            }
        }
        self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses[smallest_sample_index] = instruction_address;
        self.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts[smallest_sample_index] = 1;
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_after_rejected_proof_handler(
        &mut self,
        handler_kind: GbaMachineArm7tdmiPerformanceHandlerKind,
    ) {
        if self.enabled {
            let handler_index = handler_kind.index();
            self.generic_runtime_flush_after_rejected_proof_handler_counts[handler_index] =
                self.generic_runtime_flush_after_rejected_proof_handler_counts[handler_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_after_rejected_proof(&mut self) {
        if self.enabled {
            self.generic_runtime_flush_after_rejected_proof_count = self
                .generic_runtime_flush_after_rejected_proof_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_after_rejected_proof_source(
        &mut self,
        source: GbaMachineArm7tdmiRejectedProofRuntimeFlushSource,
    ) {
        if self.enabled {
            let source_index = source.index();
            self.generic_runtime_flush_after_rejected_proof_source_counts[source_index] =
                self.generic_runtime_flush_after_rejected_proof_source_counts[source_index].saturating_add(1);
        }
    }

    pub(crate) fn record_generic_runtime_flush_after_rejected_proof_reason(
        &mut self,
        reason: GbaMachineArm7tdmiRejectedProofRuntimeFlushReason,
    ) {
        if self.enabled {
            let reason_index = reason.index();
            self.generic_runtime_flush_after_rejected_proof_reason_counts[reason_index] =
                self.generic_runtime_flush_after_rejected_proof_reason_counts[reason_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_after_post_instruction_dma(
        &mut self,
        had_proven_quiet_window: bool,
    ) {
        if self.enabled {
            self.generic_runtime_flush_after_post_instruction_dma_count = self
                .generic_runtime_flush_after_post_instruction_dma_count
                .saturating_add(1);
            if had_proven_quiet_window {
                self.generic_runtime_flush_after_post_instruction_dma_with_proof_count = self
                    .generic_runtime_flush_after_post_instruction_dma_with_proof_count
                    .saturating_add(1);
            } else {
                self.generic_runtime_flush_after_post_instruction_dma_without_proof_count = self
                    .generic_runtime_flush_after_post_instruction_dma_without_proof_count
                    .saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_diagnostic(
        &mut self,
        address: Option<u32>,
        access_width: Option<Arm7tdmiMemoryAccessWidth>,
        stored_value: Option<u32>,
        dma_pending: bool,
    ) {
        if self.enabled {
            let aligned_address = match (address, access_width) {
                (Some(address), Some(access_width)) => Some(access_width.aligned_address(address)),
                _ => address,
            };
            let effective_dma_register_index = thumb_load_store_dma_register_bucket(address).index();
            let aligned_dma_register_index = thumb_load_store_dma_register_bucket(aligned_address).index();
            let dma_alignment_index = thumb_load_store_dma_alignment_bucket(address, access_width).index();
            let dma_pending_index = thumb_load_store_dma_pending_bucket(address, dma_pending).index();
            let dma_control_index = thumb_load_store_dma_control_bucket(address, aligned_address, access_width, stored_value, dma_pending).index();

            self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts[effective_dma_register_index] = self
                .generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts[effective_dma_register_index]
                .saturating_add(1);
            self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts[aligned_dma_register_index] = self
                .generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts[aligned_dma_register_index]
                .saturating_add(1);
            self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts[dma_alignment_index] =
                self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts[dma_alignment_index].saturating_add(1);
            self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts[dma_pending_index] =
                self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts[dma_pending_index].saturating_add(1);
            self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts[dma_control_index] =
                self.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts[dma_control_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush_after_audio_replay_unsafe(&mut self) {
        if self.enabled {
            self.generic_runtime_flush_after_audio_replay_unsafe_count = self
                .generic_runtime_flush_after_audio_replay_unsafe_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_exact_runtime_boundary_cycle(&mut self) {
        if self.enabled {
            self.exact_runtime_boundary_cycle_count = self.exact_runtime_boundary_cycle_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_scheduler_only_runtime_boundary(&mut self) {
        if self.enabled {
            self.scheduler_only_runtime_boundary_count = self.scheduler_only_runtime_boundary_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_boundary_live_reconcile(
        &mut self,
        source: GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource,
    ) {
        if self.enabled {
            self.runtime_boundary_live_reconcile_count = self.runtime_boundary_live_reconcile_count.saturating_add(1);
            let source_index = source.index();
            self.runtime_boundary_live_reconcile_source_counts[source_index] =
                self.runtime_boundary_live_reconcile_source_counts[source_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_decode_cache_lookup(
        &mut self,
        hit: bool,
        rom: bool,
    ) {
        if self.enabled {
            self.decode_cache_lookup_count = self.decode_cache_lookup_count.saturating_add(1);
            if hit {
                self.decode_cache_hit_count = self.decode_cache_hit_count.saturating_add(1);
            }
            if rom {
                self.rom_decode_cache_lookup_count = self.rom_decode_cache_lookup_count.saturating_add(1);
                if hit {
                    self.rom_decode_cache_hit_count = self.rom_decode_cache_hit_count.saturating_add(1);
                }
            }
        }
    }

    #[inline]
    pub(crate) fn record_block_cache_lookup(
        &mut self,
        hit: bool,
        rom: bool,
    ) {
        if self.enabled {
            self.block_cache_lookup_count = self.block_cache_lookup_count.saturating_add(1);
            if hit {
                self.block_cache_hit_count = self.block_cache_hit_count.saturating_add(1);
            }
            if rom {
                self.rom_block_cache_lookup_count = self.rom_block_cache_lookup_count.saturating_add(1);
                if hit {
                    self.rom_block_cache_hit_count = self.rom_block_cache_hit_count.saturating_add(1);
                }
            }
        }
    }

    #[inline]
    pub(crate) fn record_block_compile_attempt(
        &mut self,
        rom: bool,
    ) {
        if self.enabled {
            self.block_compile_attempt_count = self.block_compile_attempt_count.saturating_add(1);
            if rom {
                self.rom_block_compile_attempt_count = self.rom_block_compile_attempt_count.saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_block_compile_result(
        &mut self,
        compiled: bool,
        rom: bool,
    ) {
        if self.enabled {
            if compiled {
                self.block_compile_success_count = self.block_compile_success_count.saturating_add(1);
                if rom {
                    self.rom_block_compile_success_count = self.rom_block_compile_success_count.saturating_add(1);
                }
            } else {
                self.block_compile_negative_count = self.block_compile_negative_count.saturating_add(1);
                if rom {
                    self.rom_block_compile_negative_count = self.rom_block_compile_negative_count.saturating_add(1);
                }
            }
        }
    }

    #[inline]
    pub(crate) fn record_active_block_tail_cursor_lookup(
        &mut self,
        hit: bool,
    ) {
        if self.enabled {
            self.active_block_tail_cursor_lookup_count = self.active_block_tail_cursor_lookup_count.saturating_add(1);
            if hit {
                self.active_block_tail_cursor_hit_count = self.active_block_tail_cursor_hit_count.saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_fallback_reason(
        &mut self,
        reason: GbaMachineArm7tdmiBlockFallbackReason,
    ) {
        if self.enabled {
            let reason_index = reason.index();
            self.fallback_reason_counts[reason_index] = self.fallback_reason_counts[reason_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_handler(
        &mut self,
        handler_kind: GbaMachineArm7tdmiPerformanceHandlerKind,
    ) {
        if self.enabled {
            let handler_index = handler_kind.index();
            self.direct_safe_memory_plan_missing_handler_counts[handler_index] =
                self.direct_safe_memory_plan_missing_handler_counts[handler_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_thumb_load_store_shape(
        &mut self,
        raw_opcode_bits: u16,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(raw_opcode_bits).index();
            self.direct_safe_memory_plan_missing_thumb_load_store_shape_counts[shape_index] =
                self.direct_safe_memory_plan_missing_thumb_load_store_shape_counts[shape_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_thumb_load_store_shape_diagnostic(
        &mut self,
        raw_opcode_bits: u16,
        reason: GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
        address: Option<u32>,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(raw_opcode_bits).index();
            let reason_index = reason.index();
            let region_index = direct_safe_miss_address_region_index(address);
            let io_address_bucket_index = GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::from_address(address).index();
            self.direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts[shape_index][reason_index] =
                self.direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts[shape_index][reason_index].saturating_add(1);
            self.direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts[shape_index][region_index] =
                self.direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts[shape_index][region_index].saturating_add(1);
            self.direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts[shape_index][io_address_bucket_index] =
                self.direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts[shape_index][io_address_bucket_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape(
        &mut self,
        raw_opcode_bits: u16,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(raw_opcode_bits).index();
            self.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts[shape_index] =
                self.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts[shape_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_diagnostic(
        &mut self,
        raw_opcode_bits: u16,
        reason: GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
        address: Option<u32>,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(raw_opcode_bits).index();
            let reason_index = reason.index();
            let region_index = direct_safe_miss_address_region_index(address);
            self.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts[shape_index][reason_index] =
                self.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts[shape_index][reason_index].saturating_add(1);
            self.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts[shape_index][region_index] =
                self.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts[shape_index][region_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_access_width(
        &mut self,
        access_width: Option<Arm7tdmiMemoryAccessWidth>,
    ) {
        if self.enabled {
            let width_index = access_width
                .map(GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth::from_access_width)
                .unwrap_or(GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth::Unknown)
                .index();
            self.direct_safe_memory_plan_missing_access_width_counts[width_index] =
                self.direct_safe_memory_plan_missing_access_width_counts[width_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_address_region(
        &mut self,
        address: Option<u32>,
    ) {
        if self.enabled {
            let region_index = direct_safe_miss_address_region_index(address);
            let io_address_bucket_index = GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::from_address(address).index();
            self.direct_safe_memory_plan_missing_address_region_counts[region_index] =
                self.direct_safe_memory_plan_missing_address_region_counts[region_index].saturating_add(1);
            self.direct_safe_memory_plan_missing_io_address_bucket_counts[io_address_bucket_index] =
                self.direct_safe_memory_plan_missing_io_address_bucket_counts[io_address_bucket_index].saturating_add(1);
            if let Some(io_halfword_address_index) = direct_safe_miss_io_halfword_address_index(address) {
                let group_index = io_halfword_address_index / 32;
                let local_index = io_halfword_address_index % 32;
                self.direct_safe_memory_plan_missing_io_halfword_address_counts[group_index][local_index] =
                    self.direct_safe_memory_plan_missing_io_halfword_address_counts[group_index][local_index].saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_io_halfword_address_effect_kind(
        &mut self,
        address: Option<u32>,
        effect_kind: Option<GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind>,
    ) {
        if self.enabled
            && let Some(effect_kind) = effect_kind
            && let Some(io_halfword_address_index) = direct_safe_miss_io_halfword_address_index(address)
        {
            let group_index = io_halfword_address_index / 32;
            let local_index = io_halfword_address_index % 32;
            let counts = match effect_kind {
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Load => &mut self.direct_safe_memory_plan_missing_load_io_halfword_address_counts,
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Store => &mut self.direct_safe_memory_plan_missing_store_io_halfword_address_counts,
            };
            counts[group_index][local_index] = counts[group_index][local_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_store_fence_class(
        &mut self,
        address: Option<u32>,
        effect_kind: Option<GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind>,
    ) {
        if self.enabled && effect_kind == Some(GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Store) {
            let class_index = GbaMachineArm7tdmiDirectSafeMemoryPlanMissStoreFenceClass::from_address(address).index();
            self.direct_safe_memory_plan_missing_store_fence_class_counts[class_index] =
                self.direct_safe_memory_plan_missing_store_fence_class_counts[class_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_missing_reason(
        &mut self,
        reason: GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
    ) {
        if self.enabled {
            let reason_index = reason.index();
            self.direct_safe_memory_plan_missing_reason_counts[reason_index] =
                self.direct_safe_memory_plan_missing_reason_counts[reason_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_register_only_run_unavailable_handler(
        &mut self,
        handler_kind: GbaMachineArm7tdmiPerformanceHandlerKind,
    ) {
        if self.enabled {
            let handler_index = handler_kind.index();
            self.register_only_run_unavailable_handler_counts[handler_index] =
                self.register_only_run_unavailable_handler_counts[handler_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_register_only_run_unavailable_thumb_load_store_shape(
        &mut self,
        raw_opcode_bits: u16,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(raw_opcode_bits).index();
            self.register_only_run_unavailable_thumb_load_store_shape_counts[shape_index] =
                self.register_only_run_unavailable_thumb_load_store_shape_counts[shape_index].saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_register_only_run_unavailable_thumb_block_data_transfer_shape(
        &mut self,
        raw_opcode_bits: u16,
    ) {
        if self.enabled {
            let shape_index = GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(raw_opcode_bits).index();
            self.register_only_run_unavailable_thumb_block_data_transfer_shape_counts[shape_index] =
                self.register_only_run_unavailable_thumb_block_data_transfer_shape_counts[shape_index].saturating_add(1);
        }
    }
}

fn flattened_io_halfword_address_counts(grouped_counts: [[u64; 32]; 16]) -> [u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT] {
    let mut counts = [0; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT];
    for (group_index, group_counts) in grouped_counts.iter().enumerate() {
        for (local_index, count) in group_counts.iter().copied().enumerate() {
            counts[group_index * 32 + local_index] = count;
        }
    }
    counts
}

const fn direct_safe_miss_address_region_index(address: Option<u32>) -> usize {
    match address {
        Some(address) => ((address >> 24) & 0x0F) as usize,
        None => 0,
    }
}

fn direct_safe_miss_io_halfword_address_index(address: Option<u32>) -> Option<usize> {
    let address = address?;
    (address >> 24 == 0x04).then_some(usize::from(((address & 0x0000_03FE) >> 1) as u16))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ThumbLoadStoreDmaRegisterKind {
    SourceLow,
    SourceHigh,
    DestinationLow,
    DestinationHigh,
    Count,
    Control,
}

fn thumb_load_store_dma_register_bucket(address: Option<u32>) -> GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket {
    let Some(address) = address else {
        return GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Unknown;
    };
    if address >> 24 != 0x04 {
        return GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::NonDma;
    }
    let offset = (address & 0x0000_FFFF) as u16;
    let Some((channel_id, register_kind)) = thumb_load_store_dma_channel_register_kind(offset) else {
        return if (0x00B0..=0x00DF).contains(&offset) {
            GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::OtherDma
        } else {
            GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::NonDma
        };
    };

    match (channel_id, register_kind) {
        (GbaDmaChannelId::Dma0, ThumbLoadStoreDmaRegisterKind::SourceLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0SourceLow,
        (GbaDmaChannelId::Dma0, ThumbLoadStoreDmaRegisterKind::SourceHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0SourceHigh,
        (GbaDmaChannelId::Dma0, ThumbLoadStoreDmaRegisterKind::DestinationLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0DestinationLow,
        (GbaDmaChannelId::Dma0, ThumbLoadStoreDmaRegisterKind::DestinationHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0DestinationHigh,
        (GbaDmaChannelId::Dma0, ThumbLoadStoreDmaRegisterKind::Count) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0Count,
        (GbaDmaChannelId::Dma0, ThumbLoadStoreDmaRegisterKind::Control) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0Control,
        (GbaDmaChannelId::Dma1, ThumbLoadStoreDmaRegisterKind::SourceLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma1SourceLow,
        (GbaDmaChannelId::Dma1, ThumbLoadStoreDmaRegisterKind::SourceHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma1SourceHigh,
        (GbaDmaChannelId::Dma1, ThumbLoadStoreDmaRegisterKind::DestinationLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma1DestinationLow,
        (GbaDmaChannelId::Dma1, ThumbLoadStoreDmaRegisterKind::DestinationHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma1DestinationHigh,
        (GbaDmaChannelId::Dma1, ThumbLoadStoreDmaRegisterKind::Count) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma1Count,
        (GbaDmaChannelId::Dma1, ThumbLoadStoreDmaRegisterKind::Control) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma1Control,
        (GbaDmaChannelId::Dma2, ThumbLoadStoreDmaRegisterKind::SourceLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma2SourceLow,
        (GbaDmaChannelId::Dma2, ThumbLoadStoreDmaRegisterKind::SourceHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma2SourceHigh,
        (GbaDmaChannelId::Dma2, ThumbLoadStoreDmaRegisterKind::DestinationLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma2DestinationLow,
        (GbaDmaChannelId::Dma2, ThumbLoadStoreDmaRegisterKind::DestinationHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma2DestinationHigh,
        (GbaDmaChannelId::Dma2, ThumbLoadStoreDmaRegisterKind::Count) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma2Count,
        (GbaDmaChannelId::Dma2, ThumbLoadStoreDmaRegisterKind::Control) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma2Control,
        (GbaDmaChannelId::Dma3, ThumbLoadStoreDmaRegisterKind::SourceLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma3SourceLow,
        (GbaDmaChannelId::Dma3, ThumbLoadStoreDmaRegisterKind::SourceHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma3SourceHigh,
        (GbaDmaChannelId::Dma3, ThumbLoadStoreDmaRegisterKind::DestinationLow) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma3DestinationLow,
        (GbaDmaChannelId::Dma3, ThumbLoadStoreDmaRegisterKind::DestinationHigh) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma3DestinationHigh,
        (GbaDmaChannelId::Dma3, ThumbLoadStoreDmaRegisterKind::Count) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma3Count,
        (GbaDmaChannelId::Dma3, ThumbLoadStoreDmaRegisterKind::Control) => GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma3Control,
    }
}

fn thumb_load_store_dma_channel_register_kind(offset: u16) -> Option<(GbaDmaChannelId, ThumbLoadStoreDmaRegisterKind)> {
    for channel_id in GbaDmaChannelId::ALL {
        let (source_low, source_high) = channel_id.source_register_offsets();
        if offset == source_low {
            return Some((channel_id, ThumbLoadStoreDmaRegisterKind::SourceLow));
        }
        if offset == source_high {
            return Some((channel_id, ThumbLoadStoreDmaRegisterKind::SourceHigh));
        }

        let (destination_low, destination_high) = channel_id.destination_register_offsets();
        if offset == destination_low {
            return Some((channel_id, ThumbLoadStoreDmaRegisterKind::DestinationLow));
        }
        if offset == destination_high {
            return Some((channel_id, ThumbLoadStoreDmaRegisterKind::DestinationHigh));
        }

        if offset == channel_id.transfer_unit_count_register_offset() {
            return Some((channel_id, ThumbLoadStoreDmaRegisterKind::Count));
        }
        if offset == channel_id.control_register_offset() {
            return Some((channel_id, ThumbLoadStoreDmaRegisterKind::Control));
        }
    }
    None
}

const fn effect_footprint_composition_decision_kind_index(decision_kind: EffectGraphEffectFootprintCompositionDecisionKind) -> usize {
    match decision_kind {
        EffectGraphEffectFootprintCompositionDecisionKind::Noop => 0,
        EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate => 1,
        EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency => 2,
        EffectGraphEffectFootprintCompositionDecisionKind::BarrierDependency => 3,
    }
}

fn thumb_load_store_dma_alignment_bucket(
    address: Option<u32>,
    access_width: Option<Arm7tdmiMemoryAccessWidth>,
) -> GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket {
    let Some(address) = address else {
        return GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::Unknown;
    };
    if !thumb_load_store_address_is_dma_io(address) {
        return GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::NonDma;
    }
    let Some(access_width) = access_width else {
        return GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::Unknown;
    };
    if address == access_width.aligned_address(address) {
        GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::Aligned
    } else {
        GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::Unaligned
    }
}

fn thumb_load_store_dma_pending_bucket(
    address: Option<u32>,
    dma_pending: bool,
) -> GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket {
    let Some(address) = address else {
        return GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::Unknown;
    };
    if !thumb_load_store_address_is_dma_io(address) {
        return GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::NonDma;
    }
    if dma_pending {
        GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::PendingDma
    } else {
        GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::NoPendingDma
    }
}

fn thumb_load_store_dma_control_bucket(
    effective_address: Option<u32>,
    aligned_address: Option<u32>,
    access_width: Option<Arm7tdmiMemoryAccessWidth>,
    stored_value: Option<u32>,
    dma_pending: bool,
) -> GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket {
    let Some(effective_address) = effective_address else {
        return GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::Unknown;
    };
    if !thumb_load_store_address_is_dma_io(effective_address) {
        return GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::NonDma;
    }
    let Some((channel_id, control_raw_value)) =
        thumb_load_store_dma_control_raw_value_for_store(effective_address, aligned_address, access_width, stored_value)
    else {
        return GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::NotControlWrite;
    };

    let control = GbaDmaControl::new(control_raw_value).masked_for_channel(channel_id);
    if !control.enabled() {
        return if dma_pending {
            GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::DisabledPending
        } else {
            GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::DisabledNoPending
        };
    }
    match (control.timing(), dma_pending) {
        (GbaDmaTransferTiming::Immediate, false) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::ImmediateNoPending,
        (GbaDmaTransferTiming::Immediate, true) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::ImmediatePending,
        (GbaDmaTransferTiming::VBlank, false) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::VBlankNoPending,
        (GbaDmaTransferTiming::VBlank, true) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::VBlankPending,
        (GbaDmaTransferTiming::HBlank, false) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::HBlankNoPending,
        (GbaDmaTransferTiming::HBlank, true) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::HBlankPending,
        (GbaDmaTransferTiming::Special, false) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::SpecialNoPending,
        (GbaDmaTransferTiming::Special, true) => GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::SpecialPending,
    }
}

fn thumb_load_store_dma_control_raw_value_for_store(
    effective_address: u32,
    aligned_address: Option<u32>,
    access_width: Option<Arm7tdmiMemoryAccessWidth>,
    stored_value: Option<u32>,
) -> Option<(GbaDmaChannelId, u16)> {
    let access_width = access_width?;
    let stored_value = stored_value?;
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => {
            let offset = (effective_address & 0x0000_FFFF) as u16;
            let (channel_id, register_kind) = thumb_load_store_dma_channel_register_kind(offset)?;
            (register_kind == ThumbLoadStoreDmaRegisterKind::Control).then_some((channel_id, stored_value as u16))
        }
        Arm7tdmiMemoryAccessWidth::Word => {
            let aligned_address = aligned_address?;
            let offset = (aligned_address & 0x0000_FFFF) as u16;
            let (channel_id, register_kind) = thumb_load_store_dma_channel_register_kind(offset)?;
            (register_kind == ThumbLoadStoreDmaRegisterKind::Count).then_some((channel_id, (stored_value >> 16) as u16))
        }
        Arm7tdmiMemoryAccessWidth::Byte => None,
    }
}

fn thumb_load_store_address_is_dma_io(address: u32) -> bool {
    address >> 24 == 0x04 && (0x00B0..=0x00DF).contains(&((address & 0x0000_FFFF) as u16))
}

#[cfg(test)]
mod tests {
    use super::{
        GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT, GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT,
        GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT, GBA_MACHINE_ARM7TDMI_EFFECT_FOOTPRINT_COMPOSITION_DECISION_KIND_COUNT,
        GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT, GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT,
        GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT,
        GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT,
        GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_DECISION_KIND_COUNT, GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT,
        GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason, GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth,
        GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind, GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason, GbaMachineArm7tdmiDirectSafeSpanRunStopReason,
        GbaMachineArm7tdmiPerformanceCounters, GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
        GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason, GbaMachineArm7tdmiThumbBlockDataTransferShape,
        GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket, GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket, GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket,
        GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket, GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket, GbaMachineArm7tdmiThumbLoadStoreShape,
        effect_footprint_composition_decision_kind_index,
    };
    use crate::gba_machine::arm7tdmi_prepared_effect_group_payload::{
        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
    };
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_build_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan;
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_decision::GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind;
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_common_effect_graph::{
        EffectGraphBulkMemoryPlan, EffectGraphEffectFootprint, EffectGraphEffectFootprintCompositionDecisionKind,
        EffectGraphPreparedEffectGroupAppendOutcomeKind, EffectGraphPreparedEffectGroupBackendChoiceKind, EffectGraphPreparedEffectGroupMemberPayloadRef,
        EffectGraphPreparedEffectGroupPlan,
    };

    #[test]
    fn prepared_effect_block_execution_records_backend_class_counts() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_prepared_effect_block_entry_execution_with_class(5, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory);
        counters.record_prepared_effect_block_entry_execution_with_class(2, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BulkCopy);

        assert_eq!(counters.prepared_effect_block_entry_execution_count(), 2);
        assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 7);
        assert_eq!(
            counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
            1
        );
        assert_eq!(
            counters.prepared_effect_block_entry_execution_class_instruction_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
            5
        );
        assert_eq!(
            counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BulkCopy.index()],
            1
        );
        assert_eq!(
            counters.prepared_effect_block_entry_execution_class_instruction_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BulkCopy.index()],
            2
        );
    }

    #[test]
    fn thumb_load_store_shape_classifies_load_store_opcode_shapes() {
        assert_eq!(
            GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(0x4902),
            GbaMachineArm7tdmiThumbLoadStoreShape::LiteralLoadWord
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(0x69D1),
            GbaMachineArm7tdmiThumbLoadStoreShape::ImmediateLoadWord
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(0x6051),
            GbaMachineArm7tdmiThumbLoadStoreShape::ImmediateStoreWord
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(0x58D1),
            GbaMachineArm7tdmiThumbLoadStoreShape::RegisterLoadWord
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbLoadStoreShape::from_opcode_bits(0x50D1),
            GbaMachineArm7tdmiThumbLoadStoreShape::RegisterStoreWord
        );
    }

    #[test]
    fn thumb_load_store_shape_counters_reset_while_preserving_enabled_flag() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);
        counters.record_generic_runtime_flush_without_proof_thumb_load_store_shape_diagnostic(
            0x69D1,
            Some(0x0400_0000),
            Some(Arm7tdmiMemoryAccessWidth::Word),
            None,
            false,
        );
        counters.record_direct_safe_memory_plan_missing_thumb_load_store_shape(0x69D1);
        counters.record_direct_safe_memory_plan_missing_thumb_load_store_shape_diagnostic(
            0x69D1,
            GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion,
            Some(0x0400_0000),
        );
        counters.record_direct_safe_memory_plan_missing_access_width(Some(Arm7tdmiMemoryAccessWidth::Halfword));
        counters.record_direct_safe_memory_plan_missing_address_region(Some(0x0400_0000));
        counters.record_direct_safe_memory_plan_missing_io_halfword_address_effect_kind(
            Some(0x0400_0000),
            Some(GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Load),
        );
        counters.record_direct_safe_memory_plan_missing_reason(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion);
        let shape_index = GbaMachineArm7tdmiThumbLoadStoreShape::ImmediateLoadWord.index();
        let reason_index = GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion.index();
        let io_bucket_index = GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Display.index();

        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_counts()[GbaMachineArm7tdmiThumbLoadStoreShape::ImmediateLoadWord.index()],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_shape_counts()[GbaMachineArm7tdmiThumbLoadStoreShape::ImmediateLoadWord.index()],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + 4],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT + io_bucket_index],
            1
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT + reason_index],
            1
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + 4],
            1
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT + io_bucket_index],
            1
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_access_width_counts()[GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth::Halfword.index()],
            1
        );
        assert_eq!(counters.direct_safe_memory_plan_missing_address_region_counts()[4], 1);
        assert_eq!(
            counters.direct_safe_memory_plan_missing_reason_counts()[GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion.index()],
            1
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_io_address_bucket_counts()[GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Display.index()],
            1
        );
        assert_eq!(counters.direct_safe_memory_plan_missing_io_halfword_address_counts()[0], 1);
        assert_eq!(counters.direct_safe_memory_plan_missing_load_io_halfword_address_counts()[0], 1);
        assert_eq!(counters.direct_safe_memory_plan_missing_store_io_halfword_address_counts()[0], 0);

        counters.reset_counts();

        assert!(counters.enabled());
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_counts()[GbaMachineArm7tdmiThumbLoadStoreShape::ImmediateLoadWord.index()],
            0
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_shape_counts()[GbaMachineArm7tdmiThumbLoadStoreShape::ImmediateLoadWord.index()],
            0
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + 4],
            0
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT + io_bucket_index],
            0
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT + reason_index],
            0
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + 4],
            0
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_THUMB_LOAD_STORE_IO_ADDRESS_BUCKET_COUNT + io_bucket_index],
            0
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_access_width_counts()[GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth::Halfword.index()],
            0
        );
        assert_eq!(counters.direct_safe_memory_plan_missing_address_region_counts()[4], 0);
        assert_eq!(
            counters.direct_safe_memory_plan_missing_reason_counts()[GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion.index()],
            0
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_io_address_bucket_counts()[GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::Display.index()],
            0
        );
        assert_eq!(
            counters
                .direct_safe_memory_plan_missing_io_halfword_address_counts()
                .iter()
                .take(GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT)
                .copied()
                .sum::<u64>(),
            0
        );
        assert_eq!(
            counters
                .direct_safe_memory_plan_missing_load_io_halfword_address_counts()
                .iter()
                .take(GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT)
                .copied()
                .sum::<u64>(),
            0
        );
        assert_eq!(
            counters
                .direct_safe_memory_plan_missing_store_io_halfword_address_counts()
                .iter()
                .take(GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT)
                .copied()
                .sum::<u64>(),
            0
        );
    }

    #[test]
    fn thumb_load_store_no_proof_dma_diagnostics_split_effective_aligned_pending_and_control_state() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_generic_runtime_flush_without_proof_thumb_load_store_shape_diagnostic(
            0x6051,
            Some(0x0400_00BA),
            Some(Arm7tdmiMemoryAccessWidth::Word),
            Some(0x8000_0001),
            false,
        );
        counters.record_generic_runtime_flush_without_proof_thumb_load_store_shape_diagnostic(
            0x6051,
            Some(0x0400_00BA),
            Some(Arm7tdmiMemoryAccessWidth::Word),
            Some(0x9000_0001),
            true,
        );

        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0Control.index()],
            2
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0Count.index()],
            2
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::Unaligned.index()],
            2
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::NoPendingDma.index()],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::PendingDma.index()],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::ImmediateNoPending.index()],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::VBlankPending.index()],
            1
        );

        counters.record_generic_runtime_flush_after_post_instruction_dma(true);
        counters.record_generic_runtime_flush_after_post_instruction_dma(false);
        counters.record_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_diagnostic(
            Some(0x0400_00BA),
            Some(Arm7tdmiMemoryAccessWidth::Word),
            Some(0x8000_0001),
            false,
        );

        assert_eq!(counters.generic_runtime_flush_after_post_instruction_dma_count(), 2);
        assert_eq!(counters.generic_runtime_flush_after_post_instruction_dma_with_proof_count(), 1);
        assert_eq!(counters.generic_runtime_flush_after_post_instruction_dma_without_proof_count(), 1);
        assert_eq!(
            counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0Control.index()],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::Dma0Count.index()],
            1
        );
        assert_eq!(
            counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts()
                [GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::ImmediateNoPending.index()],
            1
        );
    }

    #[test]
    fn thumb_block_no_proof_pc_samples_keep_counts_by_address() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc(0x0800_1234);
        counters.record_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc(0x0800_1234);
        counters.record_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc(0x0300_0020);

        let addresses = counters.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses();
        let counts = counters.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts();

        assert_eq!(addresses[0], 0x0800_1234);
        assert_eq!(counts[0], 2);
        assert_eq!(addresses[1], 0x0300_0020);
        assert_eq!(counts[1], 1);
        assert_eq!(
            counts
                .iter()
                .skip(2)
                .take(GBA_MACHINE_ARM7TDMI_GENERIC_RUNTIME_FLUSH_NO_PROOF_THUMB_BLOCK_PC_SAMPLE_COUNT - 2)
                .copied()
                .sum::<u64>(),
            0
        );
    }

    #[test]
    fn rom_decode_and_block_prep_counters_reset_while_preserving_enabled_flag() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_decode_cache_lookup(true, true);
        counters.record_decode_cache_lookup(false, false);
        counters.record_block_cache_lookup(true, true);
        counters.record_block_cache_lookup(false, false);
        counters.record_block_compile_attempt(true);
        counters.record_block_compile_result(true, true);
        counters.record_block_compile_attempt(false);
        counters.record_block_compile_result(false, false);
        counters.set_shared_rom_decode_page_counts(7, 3);

        assert_eq!(counters.decode_cache_lookup_count(), 2);
        assert_eq!(counters.decode_cache_hit_count(), 1);
        assert_eq!(counters.rom_decode_cache_lookup_count(), 1);
        assert_eq!(counters.rom_decode_cache_hit_count(), 1);
        assert_eq!(counters.shared_rom_decode_page_hit_count(), 7);
        assert_eq!(counters.shared_rom_decode_page_publish_count(), 3);
        assert_eq!(counters.block_cache_lookup_count(), 2);
        assert_eq!(counters.block_cache_hit_count(), 1);
        assert_eq!(counters.rom_block_cache_lookup_count(), 1);
        assert_eq!(counters.rom_block_cache_hit_count(), 1);
        assert_eq!(counters.block_compile_attempt_count(), 2);
        assert_eq!(counters.block_compile_success_count(), 1);
        assert_eq!(counters.block_compile_negative_count(), 1);
        assert_eq!(counters.rom_block_compile_attempt_count(), 1);
        assert_eq!(counters.rom_block_compile_success_count(), 1);
        assert_eq!(counters.rom_block_compile_negative_count(), 0);

        counters.reset_counts();

        assert!(counters.enabled());
        assert_eq!(counters.decode_cache_lookup_count(), 0);
        assert_eq!(counters.rom_decode_cache_lookup_count(), 0);
        assert_eq!(counters.shared_rom_decode_page_hit_count(), 0);
        assert_eq!(counters.shared_rom_decode_page_publish_count(), 0);
        assert_eq!(counters.block_cache_lookup_count(), 0);
        assert_eq!(counters.rom_block_cache_lookup_count(), 0);
        assert_eq!(counters.block_compile_attempt_count(), 0);
        assert_eq!(counters.rom_block_compile_attempt_count(), 0);
    }

    #[test]
    fn prepared_payload_counters_reset_while_preserving_enabled_flag() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_prepared_effect_block_payload_table_init_execution(12);
        counters.record_prepared_effect_block_payload_fill_execution(16);
        counters.record_prepared_effect_block_payload_copy_execution(20);
        counters.record_prepared_effect_block_payload_block_transfer_execution(24);
        counters.record_prepared_effect_block_payload_vector_lane_candidate();
        counters.record_prepared_effect_block_payload_vector_lane_commit(32);
        counters.record_prepared_effect_block_payload_vector_lane_fallback();

        assert_eq!(counters.prepared_effect_block_payload_execution_count(), 4);
        assert_eq!(counters.prepared_effect_block_payload_transfer_byte_count(), 72);
        assert_eq!(counters.prepared_effect_block_payload_max_transfer_byte_count(), 24);
        assert_eq!(counters.prepared_effect_block_payload_table_init_count(), 1);
        assert_eq!(counters.prepared_effect_block_payload_table_init_transfer_byte_count(), 12);
        assert_eq!(counters.prepared_effect_block_payload_fill_count(), 1);
        assert_eq!(counters.prepared_effect_block_payload_fill_transfer_byte_count(), 16);
        assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
        assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 20);
        assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
        assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 24);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_candidate_count(), 1);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_commit_count(), 1);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_fallback_count(), 1);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_transfer_byte_count(), 32);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_max_transfer_byte_count(), 32);

        counters.reset_counts();

        assert!(counters.enabled());
        assert_eq!(counters.prepared_effect_block_payload_execution_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_transfer_byte_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_max_transfer_byte_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_table_init_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_table_init_transfer_byte_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_fill_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_fill_transfer_byte_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_copy_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_candidate_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_commit_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_fallback_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_transfer_byte_count(), 0);
        assert_eq!(counters.prepared_effect_block_payload_vector_lane_max_transfer_byte_count(), 0);
    }

    #[test]
    fn runtime_safe_active_tail_stitch_counters_reset_while_preserving_enabled_flag() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_runtime_safe_active_block_tail_register_run_stitch();
        counters.record_runtime_safe_active_block_tail_direct_safe_instruction_stitch();
        counters.record_runtime_safe_active_block_tail_generic_instruction_stitch();
        counters.record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(3);
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_probe(EffectGraphBulkMemoryPlan::default());
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_guard_pass();
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::AddressRangeOverflow);
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate(EffectGraphBulkMemoryPlan::default(), 8);
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill();
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy();
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback();
        counters
            .record_runtime_safe_active_block_tail_bulk_memory_plan_composition_decision(EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate);
        counters
            .record_runtime_safe_active_block_tail_bulk_memory_plan_composition_decision(EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency);
        counters.record_runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit(5);
        counters.record_runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss();
        counters.record_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate(4);
        counters.record_runtime_safe_active_block_tail_direct_safe_successor_prepared();
        counters.record_runtime_safe_active_block_tail_direct_safe_successor_hit();
        counters.record_runtime_safe_active_block_tail_direct_safe_successor_miss();
        counters.record_runtime_safe_active_block_tail_direct_safe_span_run(GbaMachineArm7tdmiDirectSafeSpanRunStopReason::TailEnded, 3);
        counters.record_runtime_safe_active_block_tail_direct_safe_span_run(GbaMachineArm7tdmiDirectSafeSpanRunStopReason::CycleBudget, 2);
        counters.record_runtime_safe_active_block_tail_preproved_direct_safe_span_run(4);
        counters.record_standard_direct_safe_preproved_memory_tail_hit(6);

        assert_eq!(counters.runtime_safe_active_block_tail_stitch_count(), 3);
        assert_eq!(counters.runtime_safe_active_block_tail_register_run_stitch_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_instruction_stitch_count(), 2);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_instruction_stitch_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_generic_instruction_stitch_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count(),
            3
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count(),
            3
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_probe_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts()
                [GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::AddressRangeOverflow.index()],
            1
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count(),
            8
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count(),
            8
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts()
                [effect_footprint_composition_decision_kind_index(EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate)],
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts()
                [effect_footprint_composition_decision_kind_index(EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency)],
            1
        );
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count(), 5);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count(), 5);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count(),
            4
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count(),
            4
        );
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_successor_prepared_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_successor_hit_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_successor_miss_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_span_run_count(), 2);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_span_run_instruction_count(), 5);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count(), 3);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_span_run_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count(), 4);
        assert_eq!(
            counters.runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count(),
            4
        );
        assert_eq!(counters.standard_direct_safe_preproved_memory_tail_hit_count(), 1);
        assert_eq!(counters.standard_direct_safe_preproved_memory_tail_instruction_count(), 6);
        assert_eq!(counters.standard_direct_safe_preproved_memory_tail_max_instruction_count(), 6);
        assert_eq!(
            counters.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts()[GbaMachineArm7tdmiDirectSafeSpanRunStopReason::TailEnded.index()],
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts()
                [GbaMachineArm7tdmiDirectSafeSpanRunStopReason::CycleBudget.index()],
            1
        );

        counters.reset_counts();

        assert!(counters.enabled());
        assert_eq!(counters.runtime_safe_active_block_tail_stitch_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_register_run_stitch_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_instruction_stitch_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_instruction_stitch_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_generic_instruction_stitch_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count(),
            0
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_probe_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts()
                [GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::AddressRangeOverflow.index()],
            0
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count(),
            0
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts(),
            [0; GBA_MACHINE_ARM7TDMI_EFFECT_FOOTPRINT_COMPOSITION_DECISION_KIND_COUNT]
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT]
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_member_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_max_member_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_parallel_candidate_transition_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_ordered_dependency_transition_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT]
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_member_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_max_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_source_instruction_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_fill_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_copy_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_transfer_byte_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_instruction_address_sum(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_noop_payload_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_unsupported_payload_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_decision_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_DECISION_KIND_COUNT]
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_fill_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_copy_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_source_instruction_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_transfer_byte_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT]
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT]
        );
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT]
        );
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count(),
            0
        );
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_successor_prepared_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_successor_hit_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_successor_miss_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_span_run_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_span_run_instruction_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_span_run_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count(),
            0
        );
        assert_eq!(counters.standard_direct_safe_preproved_memory_tail_hit_count(), 0);
        assert_eq!(counters.standard_direct_safe_preproved_memory_tail_instruction_count(), 0);
        assert_eq!(counters.standard_direct_safe_preproved_memory_tail_max_instruction_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts()[GbaMachineArm7tdmiDirectSafeSpanRunStopReason::TailEnded.index()],
            0
        );
    }

    #[test]
    fn bulk_memory_group_append_outcomes_update_common_summary_and_composition_counts() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let first_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let second_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];
        counters.set_enabled(true);

        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome(group.append_serial(&first_footprints));
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome(group.append_serial(&second_footprints));

        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome_counts()
                [EffectGraphPreparedEffectGroupAppendOutcomeKind::Started.count_index()],
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome_counts()
                [EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate.count_index()],
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_composition_decision_counts()
                [effect_footprint_composition_decision_kind_index(EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate)],
            1
        );
    }

    #[test]
    fn bulk_memory_group_snapshots_record_completed_group_shape() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let first_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let second_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];
        let third_footprints = [EffectGraphEffectFootprint::memory_read(0x0200_0020, 16)];
        counters.set_enabled(true);

        group.append_serial(&first_footprints);
        group.append_serial(&second_footprints);
        group.append_serial(&third_footprints);
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot(group.snapshot());

        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_member_count(), 3);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_max_member_count(), 3);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_parallel_candidate_transition_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_ordered_dependency_transition_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts()
                [EffectGraphPreparedEffectGroupBackendChoiceKind::MixedDependencyRegion.count_index()],
            1
        );
    }

    #[test]
    fn bulk_memory_group_serial_handoffs_record_completed_group_shape() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        let first_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let second_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];
        counters.set_enabled(true);

        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 3),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                0x0800_0100,
                12,
                0x0200_0000,
                0x0000_00ab,
                4,
                3,
            )),
            &first_footprints,
        );
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0104, 4),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_copy(
                0x0800_0104,
                16,
                0x0200_0040,
                0x0200_0080,
                4,
                4,
                2,
            )),
            &second_footprints,
        );
        let serial_handoff = group.serial_handoff();
        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff(serial_handoff);

        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_member_count(), 2);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_max_member_count(),
            2
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_source_instruction_count(),
            7
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_member_count(),
            2
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_fill_member_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_copy_member_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_transfer_byte_count(),
            28
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_bulk_memory_instruction_address_sum(),
            0x1000_0204
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_noop_payload_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_unsupported_payload_member_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_decision_counts()
                [GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::ExecutableBulkMemory.count_ordinal()],
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_member_count(),
            2
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_fill_member_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_copy_member_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_source_instruction_count(),
            7
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_transfer_byte_count(),
            28
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT]
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT]
        );
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count(), 0);
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count(), 0);
        assert_eq!(
            counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts(),
            [0; GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_GROUP_SERIAL_BULK_EXECUTION_REJECT_REASON_COUNT]
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_group_snapshot_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_backend_choice_counts()
                [EffectGraphPreparedEffectGroupBackendChoiceKind::ParallelCandidateRegion.count_index()],
            1
        );
    }

    #[test]
    fn bulk_memory_group_serial_handoffs_record_bulk_execution_reject_reasons() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        let footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        counters.set_enabled(true);

        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 3),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                0x0800_0100,
                16,
                0x0200_0000,
                0x0000_00ab,
                4,
                3,
            )),
            &footprints,
        );

        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff(group.serial_handoff());

        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff_executable_bulk_memory_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_plan_count(),
            0
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts()
                [GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::InvalidTransferShape.index()],
            1
        );
    }

    #[test]
    fn bulk_memory_group_serial_bulk_memory_commit_validation_rejects_record_reason_counts() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject(
            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnavailableFillSurface,
        );

        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject_reason_counts()
                [GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnavailableFillSurface.index()],
            1
        );
    }

    #[test]
    fn runtime_safe_active_tail_serial_bulk_memory_commit_counters_record_attempts_and_outcomes() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);

        counters.record_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt();
        counters.record_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed();
        counters.record_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt();
        counters.record_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject(
            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnavailableCopySurface,
        );

        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count(), 2);
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts()
                [GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnavailableCopySurface.index()],
            1
        );
    }

    #[test]
    fn bulk_memory_group_serial_handoffs_reject_unsupported_access_widths() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        let footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 9)];
        counters.set_enabled(true);

        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 3),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                0x0800_0100,
                9,
                0x0200_0000,
                0x0000_00ab,
                3,
                3,
            )),
            &footprints,
        );

        counters.record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff(group.serial_handoff());

        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_count(),
            1
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_execution_reject_reason_counts()
                [GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnsupportedAccessWidth.index()],
            1
        );
    }

    #[test]
    fn thumb_block_data_transfer_shape_diagnostic_counters_join_shape_to_reason_and_region() {
        let mut counters = GbaMachineArm7tdmiPerformanceCounters::default();
        counters.set_enabled(true);
        counters.record_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_diagnostic(
            0xC306,
            GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion,
            Some(0x0800_0000),
        );

        let shape_index = GbaMachineArm7tdmiThumbBlockDataTransferShape::StoreMultipleNoProgramCounter.index();
        let reason_index = GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion.index();
        let region_index = 8;
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT + reason_index],
            1
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + region_index],
            1
        );

        counters.reset_counts();

        assert!(counters.enabled());
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_REASON_COUNT + reason_index],
            0
        );
        assert_eq!(
            counters.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts()
                [shape_index * GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_ADDRESS_REGION_COUNT + region_index],
            0
        );
    }

    #[test]
    fn thumb_block_data_transfer_shape_classifies_stack_and_multiple_transfer_shapes() {
        assert_eq!(
            GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(0xB530),
            GbaMachineArm7tdmiThumbBlockDataTransferShape::PushLinkRegister
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(0xB430),
            GbaMachineArm7tdmiThumbBlockDataTransferShape::PushNoLinkRegister
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(0xBC30),
            GbaMachineArm7tdmiThumbBlockDataTransferShape::PopNoProgramCounter
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(0xBD30),
            GbaMachineArm7tdmiThumbBlockDataTransferShape::PopProgramCounter
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(0xC306),
            GbaMachineArm7tdmiThumbBlockDataTransferShape::StoreMultipleNoProgramCounter
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(0xC904),
            GbaMachineArm7tdmiThumbBlockDataTransferShape::LoadMultipleWritebackNoProgramCounter
        );
        assert_eq!(
            GbaMachineArm7tdmiThumbBlockDataTransferShape::from_opcode_bits(0xC803),
            GbaMachineArm7tdmiThumbBlockDataTransferShape::LoadMultipleBaseInListNoProgramCounter
        );
    }
}
