use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode, Arm7tdmiArmSingleDataTransferOffset,
    Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation,
    decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_arm_single_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::{
    ArmDataProcessingExecutionOutcome, ArmShiftAmount, ArmShiftedRegisterOperandSpec, ThumbDataProcessingEffect, ThumbRegisterOperationExecutionOutcome,
    evaluate_arm_shifted_register_operand,
};
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_io::{GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET};
use emulation_gba_memory::GbaMemoryMapDirectSafeLoadSurface;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailRunStep, GbaMachineArm7tdmiRunAudioMmioReplayStep};
use super::arm7tdmi_direct_safe_load_value::{direct_safe_arm_halfword_signed_load_value, direct_safe_thumb_register_offset_load_value};
use super::arm7tdmi_dma_store_target::{dma_halfword_store_target, dma_word_store_target};
use super::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload, GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor,
    GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind, GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    GbaMachineArm7tdmiPreparedRegisterEffectOp,
};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use super::arm7tdmi_safe_io_store::{
    audio_byte_store_can_execute_in_active_tail, audio_halfword_store_can_execute_in_active_tail, audio_word_store_can_execute_in_active_tail,
    interrupt_control_halfword_store_can_execute_in_active_tail, ppu_halfword_store_can_execute_in_active_tail, ppu_word_store_can_execute_in_active_tail,
    safe_io_thumb_store_requires_post_instruction_dma_service, safe_io_thumb_store_requires_runtime_flush_after_store,
    timer_halfword_store_can_execute_in_active_tail, timer_word_store_can_execute_in_active_tail, waitcnt_halfword_store_can_execute_in_active_tail,
};
use super::arm7tdmi_store_value::direct_safe_arm_store_value;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan, GbaMachineArm7tdmiInstructionTimingOutcome,
    direct_safe_load_materialized_instruction_timing_outcome, direct_safe_store_materialized_instruction_timing_outcome,
    register_only_materialized_instruction_timing_outcome,
};
use super::audio_mmio_replay::GbaMachineInstructionAudioMmioReplayPlan;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason, GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
};

const THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK: u32 = 0xFFFF_FFFC;
const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_REGISTER_JOYCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_JOYCNT_OFFSET as u32;
const GBA_IO_REGISTER_KEYCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_KEYCNT_OFFSET as u32;
const PREPARED_DIRECT_MEMORY_SELF_LOOP_CONTINUATION_MIN_CYCLE_COUNT: u32 = 32;

struct PreparedDirectMemoryStoreExecution {
    audio_mmio_replay_plan: Option<GbaMachineInstructionAudioMmioReplayPlan>,
    materialized_timing_outcome: Option<GbaMachineArm7tdmiInstructionTimingOutcome>,
    requires_post_instruction_dma_service: bool,
    requires_runtime_flush_after_store: bool,
}

impl PreparedDirectMemoryStoreExecution {
    const fn runtime_quiet() -> Self {
        Self {
            audio_mmio_replay_plan: None,
            materialized_timing_outcome: None,
            requires_post_instruction_dma_service: false,
            requires_runtime_flush_after_store: false,
        }
    }

    const fn runtime_boundary_without_replay(
        requires_runtime_flush_after_store: bool,
        requires_post_instruction_dma_service: bool,
    ) -> Self {
        Self {
            audio_mmio_replay_plan: None,
            materialized_timing_outcome: None,
            requires_post_instruction_dma_service,
            requires_runtime_flush_after_store,
        }
    }

    fn audio_mmio_replay(
        materialized_timing_outcome: GbaMachineArm7tdmiInstructionTimingOutcome,
        audio_mmio_replay_plan: Option<GbaMachineInstructionAudioMmioReplayPlan>,
    ) -> Self {
        Self {
            audio_mmio_replay_plan,
            materialized_timing_outcome: Some(materialized_timing_outcome),
            requires_post_instruction_dma_service: false,
            requires_runtime_flush_after_store: true,
        }
    }
}

fn prepared_direct_memory_dma_halfword_load_is_runtime_quiet(local_address: u16) -> bool {
    GbaDmaChannelId::ALL.iter().any(|channel_id| {
        let (source_lo_offset, source_hi_offset) = channel_id.source_register_offsets();
        let (destination_lo_offset, destination_hi_offset) = channel_id.destination_register_offsets();
        local_address == source_lo_offset
            || local_address == source_hi_offset
            || local_address == destination_lo_offset
            || local_address == destination_hi_offset
            || local_address == channel_id.transfer_unit_count_register_offset()
            || local_address == channel_id.control_register_offset()
    })
}

fn prepared_direct_memory_dma_word_load_is_runtime_quiet(local_address: u16) -> bool {
    let Some(upper_halfword_address) = local_address.checked_add(2) else {
        return false;
    };

    prepared_direct_memory_dma_halfword_load_is_runtime_quiet(local_address)
        && prepared_direct_memory_dma_halfword_load_is_runtime_quiet(upper_halfword_address)
}

const fn prepared_direct_memory_interrupt_control_load_is_runtime_quiet(
    load_surface: GbaMemoryMapDirectSafeLoadSurface,
    dma_pending: bool,
) -> bool {
    !dma_pending
        && matches!(
            load_surface,
            GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword
                | GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword
                | GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword
        )
}

fn prepared_direct_memory_load_surface_is_runtime_quiet(
    load_surface: GbaMemoryMapDirectSafeLoadSurface,
    dma_pending: bool,
) -> bool {
    match load_surface {
        GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword { local_address } => {
            !dma_pending && prepared_direct_memory_dma_halfword_load_is_runtime_quiet(local_address)
        }
        GbaMemoryMapDirectSafeLoadSurface::IoDmaWord { local_address } => !dma_pending && prepared_direct_memory_dma_word_load_is_runtime_quiet(local_address),
        GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword => prepared_direct_memory_interrupt_control_load_is_runtime_quiet(load_surface, dma_pending),
        GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlByte { .. }
        | GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoTimerControlHalfword { .. } => !dma_pending,
        GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword => !dma_pending,
        GbaMemoryMapDirectSafeLoadSurface::IoByte { .. } => false,
        _ => true,
    }
}

const fn prepared_direct_memory_self_loop_has_continuation_budget(
    total_cycle_count: u32,
    max_cycle_count: u32,
) -> bool {
    total_cycle_count.saturating_add(PREPARED_DIRECT_MEMORY_SELF_LOOP_CONTINUATION_MIN_CYCLE_COUNT) <= max_cycle_count
}

const fn prepared_direct_memory_backend_should_validate_current_execution(current_execution_already_guarded: bool) -> bool {
    cfg!(any(test, debug_assertions)) || !current_execution_already_guarded
}

pub(super) const fn prepared_static_thumb_direct_memory_poll_loop_min_cycle_budget() -> u32 {
    PREPARED_DIRECT_MEMORY_SELF_LOOP_CONTINUATION_MIN_CYCLE_COUNT
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart {
    Entry,
    CompareTail,
    TerminalBranchTail,
}

pub(super) fn prepared_static_thumb_direct_memory_poll_loop_entry_is_supported(
    run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    exit_contract: EffectGraphPreparedExitContract,
) -> bool {
    if run_contract.execution_mode() != ArmExecutionMode::Thumb
        || run_contract.max_cycle_count() == 0
        || run_contract.op_count() != 2
        || direct_memory_payload.op_count() != 2
        || direct_memory_payload.memory_op_count() != 1
        || direct_memory_payload.memory_op_offset() != 0
        || direct_memory_payload.register_op_start_offset() != 0
        || !exit_contract.has_dynamic_exit()
        || !memory_effect_layout.is_known()
        || memory_effect_layout.is_block_effect()
        || !memory_effect_layout.is_read_effect()
        || memory_effect_layout.is_write_effect()
        || memory_effect_layout.transfer_count() != 1
        || u32::try_from(exit_contract.terminal_instruction_address()).unwrap_or(0)
            != run_contract
                .instruction_address()
                .wrapping_add(u32::from(run_contract.op_count()) * u32::from(run_contract.execution_mode().instruction_width_bytes()))
        || u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0) != run_contract.instruction_address().wrapping_add(4)
    {
        return false;
    }
    let Some(data_register_index) = memory_effect_layout.data_register_index() else {
        return false;
    };
    if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
        return false;
    }
    matches!(
        direct_memory_payload.register_ops().op(0),
        GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(ThumbDataProcessingEffect::CompareImmediate {
            register_index,
            ..
        }) if register_index == usize::from(data_register_index)
    )
}

fn prepared_direct_memory_audio_store_can_execute(
    data_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => audio_byte_store_can_execute_in_active_tail(data_address),
        Arm7tdmiMemoryAccessWidth::Halfword => audio_halfword_store_can_execute_in_active_tail(data_address),
        Arm7tdmiMemoryAccessWidth::Word => audio_word_store_can_execute_in_active_tail(data_address),
    }
}

fn prepared_direct_memory_store_is_dma(
    data_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => dma_halfword_store_target(data_address).is_some(),
        Arm7tdmiMemoryAccessWidth::Word => dma_word_store_target(data_address).is_some(),
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

fn prepared_direct_memory_timer_store_can_execute(
    data_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => timer_halfword_store_can_execute_in_active_tail(data_address),
        Arm7tdmiMemoryAccessWidth::Word => timer_word_store_can_execute_in_active_tail(data_address),
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

fn prepared_direct_memory_ppu_store_can_execute(
    data_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => ppu_halfword_store_can_execute_in_active_tail(data_address),
        Arm7tdmiMemoryAccessWidth::Word => ppu_word_store_can_execute_in_active_tail(data_address),
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

fn prepared_direct_memory_key_control_store_can_execute(
    data_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    access_width == Arm7tdmiMemoryAccessWidth::Halfword && data_address == GBA_IO_REGISTER_KEYCNT_ADDRESS
}

fn prepared_direct_memory_joy_control_store_can_execute(
    data_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    access_width == Arm7tdmiMemoryAccessWidth::Halfword && data_address == GBA_IO_REGISTER_JOYCNT_ADDRESS
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PreparedArmDirectMemoryOpcode {
    base_register_index: usize,
    data_register_index: usize,
    access_width: Arm7tdmiMemoryAccessWidth,
    offset: PreparedDirectMemoryAddressOffset,
    pre_index: bool,
    writeback: bool,
    is_read_effect: bool,
    load_transform: PreparedDirectMemoryLoadTransform,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PreparedDirectMemoryAddressOffset {
    Immediate { value: u32, add: bool },
    ArmRegister { operand_spec: ArmShiftedRegisterOperandSpec, add: bool },
    Register { register_index: usize, add: bool },
    ThumbLiteral(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PreparedDirectMemoryLoadTransform {
    None,
    ArmHalfwordSigned,
    ThumbRegisterOffset,
}

const fn prepared_thumb_load_store_operation_access(operation: Arm7tdmiThumbLoadStoreOperation) -> (Arm7tdmiMemoryAccessWidth, bool) {
    match operation {
        Arm7tdmiThumbLoadStoreOperation::LoadByte => (Arm7tdmiMemoryAccessWidth::Byte, true),
        Arm7tdmiThumbLoadStoreOperation::LoadHalfword => (Arm7tdmiMemoryAccessWidth::Halfword, true),
        Arm7tdmiThumbLoadStoreOperation::LoadWord => (Arm7tdmiMemoryAccessWidth::Word, true),
        Arm7tdmiThumbLoadStoreOperation::StoreByte => (Arm7tdmiMemoryAccessWidth::Byte, false),
        Arm7tdmiThumbLoadStoreOperation::StoreHalfword => (Arm7tdmiMemoryAccessWidth::Halfword, false),
        Arm7tdmiThumbLoadStoreOperation::StoreWord => (Arm7tdmiMemoryAccessWidth::Word, false),
        Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => (Arm7tdmiMemoryAccessWidth::Byte, true),
        Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => (Arm7tdmiMemoryAccessWidth::Halfword, true),
    }
}

fn prepared_arm_direct_memory_opcode(opcode_bits: u32) -> Option<PreparedArmDirectMemoryOpcode> {
    if opcode_bits >> 28 != 0xE {
        return None;
    }
    if let Some(opcode) = prepared_arm_single_direct_memory_opcode(opcode_bits) {
        return Some(opcode);
    }
    match decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits)? {
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset),
        } if (pre_index || writeback)
            && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && !(writeback && base_register_index == destination_register_index) =>
        {
            Some(PreparedArmDirectMemoryOpcode {
                base_register_index,
                data_register_index: destination_register_index,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
                offset: PreparedDirectMemoryAddressOffset::Immediate {
                    value: immediate_offset,
                    add: add_offset,
                },
                pre_index,
                writeback,
                is_read_effect: true,
                load_transform: PreparedDirectMemoryLoadTransform::ArmHalfwordSigned,
            })
        }
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index),
        } if (pre_index || writeback)
            && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && !(writeback && base_register_index == destination_register_index)
            && offset_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX =>
        {
            Some(PreparedArmDirectMemoryOpcode {
                base_register_index,
                data_register_index: destination_register_index,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
                offset: PreparedDirectMemoryAddressOffset::Register {
                    register_index: offset_register_index,
                    add: add_offset,
                },
                pre_index,
                writeback,
                is_read_effect: true,
                load_transform: PreparedDirectMemoryLoadTransform::ArmHalfwordSigned,
            })
        }
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } if (pre_index || writeback)
            && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && !(writeback && base_register_index == destination_register_index) =>
        {
            prepared_arm_halfword_signed_load_opcode(
                base_register_index,
                destination_register_index,
                Arm7tdmiMemoryAccessWidth::Byte,
                add_offset,
                pre_index,
                writeback,
                offset,
            )
        }
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } if (pre_index || writeback)
            && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && !(writeback && base_register_index == destination_register_index) =>
        {
            prepared_arm_halfword_signed_load_opcode(
                base_register_index,
                destination_register_index,
                Arm7tdmiMemoryAccessWidth::Halfword,
                add_offset,
                pre_index,
                writeback,
                offset,
            )
        }
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset),
        } if (pre_index || writeback) && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX => Some(PreparedArmDirectMemoryOpcode {
            base_register_index,
            data_register_index: source_register_index,
            access_width: Arm7tdmiMemoryAccessWidth::Halfword,
            offset: PreparedDirectMemoryAddressOffset::Immediate {
                value: immediate_offset,
                add: add_offset,
            },
            pre_index,
            writeback,
            is_read_effect: false,
            load_transform: PreparedDirectMemoryLoadTransform::None,
        }),
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index),
        } if (pre_index || writeback)
            && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && offset_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX =>
        {
            Some(PreparedArmDirectMemoryOpcode {
                base_register_index,
                data_register_index: source_register_index,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
                offset: PreparedDirectMemoryAddressOffset::Register {
                    register_index: offset_register_index,
                    add: add_offset,
                },
                pre_index,
                writeback,
                is_read_effect: false,
                load_transform: PreparedDirectMemoryLoadTransform::None,
            })
        }
        _ => None,
    }
}

fn prepared_arm_single_direct_memory_opcode(opcode_bits: u32) -> Option<PreparedArmDirectMemoryOpcode> {
    match decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)? {
        Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset),
        } if (pre_index || writeback)
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && (base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX || (pre_index && !writeback))
            && !(writeback && base_register_index == destination_register_index) =>
        {
            Some(PreparedArmDirectMemoryOpcode {
                base_register_index,
                data_register_index: destination_register_index,
                access_width,
                offset: PreparedDirectMemoryAddressOffset::Immediate {
                    value: immediate_offset,
                    add: add_offset,
                },
                pre_index,
                writeback,
                is_read_effect: true,
                load_transform: PreparedDirectMemoryLoadTransform::None,
            })
        }
        Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec),
        } if (pre_index || writeback)
            && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && !(writeback && base_register_index == destination_register_index)
            && arm_register_offset_operand_is_static_preparable(offset_operand_spec) =>
        {
            Some(PreparedArmDirectMemoryOpcode {
                base_register_index,
                data_register_index: destination_register_index,
                access_width,
                offset: PreparedDirectMemoryAddressOffset::ArmRegister {
                    operand_spec: offset_operand_spec,
                    add: add_offset,
                },
                pre_index,
                writeback,
                is_read_effect: true,
                load_transform: PreparedDirectMemoryLoadTransform::None,
            })
        }
        Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            source_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset),
        } if (pre_index || writeback) && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX => Some(PreparedArmDirectMemoryOpcode {
            base_register_index,
            data_register_index: source_register_index,
            access_width,
            offset: PreparedDirectMemoryAddressOffset::Immediate {
                value: immediate_offset,
                add: add_offset,
            },
            pre_index,
            writeback,
            is_read_effect: false,
            load_transform: PreparedDirectMemoryLoadTransform::None,
        }),
        Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            source_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec),
        } if (pre_index || writeback)
            && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && arm_register_offset_operand_is_static_preparable(offset_operand_spec) =>
        {
            Some(PreparedArmDirectMemoryOpcode {
                base_register_index,
                data_register_index: source_register_index,
                access_width,
                offset: PreparedDirectMemoryAddressOffset::ArmRegister {
                    operand_spec: offset_operand_spec,
                    add: add_offset,
                },
                pre_index,
                writeback,
                is_read_effect: false,
                load_transform: PreparedDirectMemoryLoadTransform::None,
            })
        }
        _ => None,
    }
}

const fn arm_register_offset_operand_is_static_preparable(offset_operand_spec: ArmShiftedRegisterOperandSpec) -> bool {
    offset_operand_spec.source_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
        && !matches!(offset_operand_spec.shift_amount, ArmShiftAmount::Register(ARM_PROGRAM_COUNTER_REGISTER_INDEX))
}

fn prepared_arm_halfword_signed_load_opcode(
    base_register_index: usize,
    data_register_index: usize,
    access_width: Arm7tdmiMemoryAccessWidth,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
) -> Option<PreparedArmDirectMemoryOpcode> {
    let offset = match offset {
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => PreparedDirectMemoryAddressOffset::Immediate {
            value: immediate_offset,
            add: add_offset,
        },
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => {
            if offset_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                return None;
            }
            PreparedDirectMemoryAddressOffset::Register {
                register_index: offset_register_index,
                add: add_offset,
            }
        }
    };
    Some(PreparedArmDirectMemoryOpcode {
        base_register_index,
        data_register_index,
        access_width,
        offset,
        pre_index,
        writeback,
        is_read_effect: true,
        load_transform: PreparedDirectMemoryLoadTransform::ArmHalfwordSigned,
    })
}

impl GbaMachine {
    fn record_prepared_direct_memory_runtime_guard(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        reason: GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason,
        guarded_address: Option<u32>,
    ) {
        self.arm7tdmi_performance_counters
            .record_prepared_direct_memory_runtime_guard(reason, run_contract.instruction_address(), guarded_address);
    }

    fn record_prepared_direct_memory_runtime_cycle_floor(
        &mut self,
        run_contract: &GbaMachineArm7tdmiPreparedStaticEntryContract,
        cycle_count: u32,
    ) {
        self.record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(run_contract, cycle_count);
    }

    pub(super) fn prepared_static_direct_memory_first_op_cycle_floor_for_span_member(
        &self,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        first_op_cycle_floor: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor,
    ) -> Option<u32> {
        if first_op_cycle_floor.kind() == GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::None {
            return None;
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        match first_op_cycle_floor.kind() {
            GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::None => None,
            GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::RegisterPrefix => {
                let timing_outcome = register_only_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    self.arm7tdmi_game_pak_prefetch_state,
                    self.arm7tdmi_timing_surface,
                    0,
                )
                .ok()?;
                Some(timing_outcome.total_cycle_count())
            }
            GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::Load | GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::Store => {
                let access_width = match first_op_cycle_floor.access_byte_width() {
                    1 => Arm7tdmiMemoryAccessWidth::Byte,
                    2 => Arm7tdmiMemoryAccessWidth::Halfword,
                    4 => Arm7tdmiMemoryAccessWidth::Word,
                    _ => return None,
                };
                let data_address = self
                    .arm7tdmi_register_file()
                    .read_register(usize::from(first_op_cycle_floor.base_register_index()))
                    .ok()?
                    .wrapping_add(first_op_cycle_floor.start_offset());
                if data_address != access_width.aligned_address(data_address) {
                    return None;
                }
                let instruction_access_width = instruction_fetch_timing_plan.access_width();
                let timing_outcome = if first_op_cycle_floor.kind() == GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::Load {
                    direct_safe_load_materialized_instruction_timing_outcome(
                        fetch_kind,
                        instruction_address,
                        instruction_fetch_timing_plan,
                        instruction_access_width,
                        data_address,
                        access_width,
                        self.arm7tdmi_game_pak_prefetch_state,
                        self.arm7tdmi_timing_surface,
                    )
                    .ok()?
                } else {
                    direct_safe_store_materialized_instruction_timing_outcome(
                        fetch_kind,
                        instruction_address,
                        instruction_fetch_timing_plan,
                        instruction_access_width,
                        data_address,
                        access_width,
                        self.arm7tdmi_game_pak_prefetch_state,
                        self.arm7tdmi_timing_surface,
                    )
                    .ok()?
                };
                Some(timing_outcome.total_cycle_count())
            }
            GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::OpcodeDirectMemoryAccess => {
                self.prepared_static_opcode_direct_memory_first_op_cycle_floor(instruction_address, instruction_fetch_timing_plan, fetch_kind)
            }
        }
    }

    fn prepared_static_opcode_direct_memory_first_op_cycle_floor(
        &self,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
    ) -> Option<u32> {
        let execution_mode = if instruction_fetch_timing_plan.instruction_width_bytes() == ArmExecutionMode::Arm.instruction_width_bytes() {
            ArmExecutionMode::Arm
        } else {
            ArmExecutionMode::Thumb
        };
        let (base_register_index, address_offset, pre_index, access_width, is_read_effect) = match execution_mode {
            ArmExecutionMode::Arm => {
                let opcode_bits = self
                    .memory_map
                    .load_common_visible_rom_opcode_bits(instruction_address, Arm7tdmiMemoryAccessWidth::Word)
                    .ok()?;
                let opcode = prepared_arm_direct_memory_opcode(opcode_bits)?;
                (
                    opcode.base_register_index,
                    opcode.offset,
                    opcode.pre_index,
                    opcode.access_width,
                    opcode.is_read_effect,
                )
            }
            ArmExecutionMode::Thumb => {
                let opcode_bits = self
                    .memory_map
                    .load_common_visible_rom_opcode_bits(instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
                    .ok()? as u16;
                let opcode = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits)?;
                match opcode {
                    Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                        base_register_index,
                        immediate_offset,
                        operation,
                        ..
                    } => {
                        let (access_width, is_read_effect) = prepared_thumb_load_store_operation_access(operation);
                        (
                            base_register_index,
                            PreparedDirectMemoryAddressOffset::Immediate {
                                value: immediate_offset,
                                add: true,
                            },
                            true,
                            access_width,
                            is_read_effect,
                        )
                    }
                    Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                        base_register_index,
                        offset_register_index,
                        operation,
                        ..
                    } => {
                        let (access_width, is_read_effect) = prepared_thumb_load_store_operation_access(operation);
                        (
                            base_register_index,
                            PreparedDirectMemoryAddressOffset::Register {
                                register_index: offset_register_index,
                                add: true,
                            },
                            true,
                            access_width,
                            is_read_effect,
                        )
                    }
                    Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { immediate_offset, .. } => (
                        ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                        PreparedDirectMemoryAddressOffset::ThumbLiteral(immediate_offset),
                        true,
                        Arm7tdmiMemoryAccessWidth::Word,
                        true,
                    ),
                }
            }
        };
        let register_file = self.arm7tdmi_register_file();
        let base_address = match address_offset {
            PreparedDirectMemoryAddressOffset::ThumbLiteral(_) => {
                register_file
                    .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                    .ok()?
                    & THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK
            }
            _ => register_file.read_register(base_register_index).ok()?,
        };
        let (offset_value, add_offset) = match address_offset {
            PreparedDirectMemoryAddressOffset::Immediate { value, add } => (value, add),
            PreparedDirectMemoryAddressOffset::ArmRegister { operand_spec, add } => (
                evaluate_arm_shifted_register_operand(register_file, operand_spec)
                    .ok()?
                    .value,
                add,
            ),
            PreparedDirectMemoryAddressOffset::Register { register_index, add } => (register_file.read_register(register_index).ok()?, add),
            PreparedDirectMemoryAddressOffset::ThumbLiteral(immediate_offset) => (immediate_offset, true),
        };
        let indexed_address = if add_offset {
            base_address.wrapping_add(offset_value)
        } else {
            base_address.wrapping_sub(offset_value)
        };
        let data_address = if pre_index { indexed_address } else { base_address };
        if data_address != access_width.aligned_address(data_address) {
            return None;
        }
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let timing_outcome = if is_read_effect {
            direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )
            .ok()?
        } else {
            direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )
            .ok()?
        };
        Some(timing_outcome.total_cycle_count())
    }

    fn try_store_prepared_direct_memory_value(
        &mut self,
        data_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        store_value: u32,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        game_pak_prefetch_state: Option<super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState>,
    ) -> Result<Option<PreparedDirectMemoryStoreExecution>, DolrusError> {
        if let Some(store_surface) = self
            .memory_map
            .direct_safe_store_surface(data_address, access_width)
        {
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, access_width);
            self.memory_map
                .store_direct_safe_value(store_surface, access_width, store_value)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_quiet()));
        }

        if prepared_direct_memory_audio_store_can_execute(data_address, access_width) {
            let instruction_access_width = instruction_fetch_timing_plan.access_width();
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .begin_materialized_instruction_cycle_counting_with_fetch_facts(
                    fetch_kind,
                    instruction_address,
                    instruction_access_width,
                    instruction_fetch_timing_plan.access_region(),
                    execution_mode,
                    game_pak_prefetch_state,
                )?;
            execution_context
                .memory_view
                .record_materialized_current_opcode_fetch()?;
            execution_context
                .memory_view
                .store(data_address, access_width, store_value)?;
            let materialized_timing_outcome = execution_context
                .memory_view
                .finish_instruction_cycle_counting()?;
            let audio_mmio_replay_plan = execution_context
                .memory_view
                .finish_instruction_audio_mmio_replay_plan();
            return Ok(Some(PreparedDirectMemoryStoreExecution::audio_mmio_replay(
                materialized_timing_outcome,
                audio_mmio_replay_plan,
            )));
        }

        if prepared_direct_memory_store_is_dma(data_address, access_width) {
            let can_execute = match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => self.dma_halfword_store_can_execute_in_active_tail(data_address, store_value as u16)?,
                Arm7tdmiMemoryAccessWidth::Word => self.dma_word_store_can_execute_in_active_tail(data_address, store_value)?,
                Arm7tdmiMemoryAccessWidth::Byte => false,
            };
            if !can_execute {
                return Ok(None);
            }
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(data_address, access_width, store_value)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_boundary_without_replay(
                safe_io_thumb_store_requires_runtime_flush_after_store(data_address, access_width, store_value),
                safe_io_thumb_store_requires_post_instruction_dma_service(data_address, access_width, store_value),
            )));
        }

        if access_width == Arm7tdmiMemoryAccessWidth::Halfword && interrupt_control_halfword_store_can_execute_in_active_tail(data_address) {
            if !self.interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(data_address, store_value as u16)? {
                return Ok(None);
            }
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(data_address, access_width, store_value)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_boundary_without_replay(true, false)));
        }

        if access_width == Arm7tdmiMemoryAccessWidth::Halfword && waitcnt_halfword_store_can_execute_in_active_tail(data_address) {
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(data_address, access_width, store_value)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_boundary_without_replay(true, false)));
        }

        if prepared_direct_memory_timer_store_can_execute(data_address, access_width) {
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(data_address, access_width, store_value)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_boundary_without_replay(true, false)));
        }

        if prepared_direct_memory_ppu_store_can_execute(data_address, access_width) {
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(data_address, access_width, store_value)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_boundary_without_replay(true, false)));
        }

        if prepared_direct_memory_key_control_store_can_execute(data_address, access_width) {
            self.write_key_control(store_value as u16)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_boundary_without_replay(true, false)));
        }

        if prepared_direct_memory_joy_control_store_can_execute(data_address, access_width) {
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(data_address, access_width, store_value)?;
            return Ok(Some(PreparedDirectMemoryStoreExecution::runtime_boundary_without_replay(true, false)));
        }

        Ok(None)
    }

    fn try_execute_prepared_static_thumb_direct_memory_poll_loop_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        self.try_execute_prepared_static_thumb_direct_memory_poll_loop_entry_run_from_start(
            run_contract,
            memory_effect_layout,
            direct_memory_payload,
            exit_contract,
            GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry,
            false,
            false,
        )
    }

    pub(super) fn try_execute_prepared_static_known_thumb_direct_memory_poll_loop_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        self.try_execute_prepared_static_thumb_direct_memory_poll_loop_entry_run_from_start(
            run_contract,
            memory_effect_layout,
            direct_memory_payload,
            exit_contract,
            GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry,
            false,
            true,
        )
    }

    pub(super) fn try_execute_prepared_static_known_thumb_direct_memory_poll_loop_tail_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        exit_contract: EffectGraphPreparedExitContract,
        start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if start == GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry {
            return Ok(None);
        }
        self.try_execute_prepared_static_thumb_direct_memory_poll_loop_entry_run_from_start(
            run_contract,
            memory_effect_layout,
            direct_memory_payload,
            exit_contract,
            start,
            true,
            true,
        )
    }

    fn try_execute_prepared_static_thumb_direct_memory_poll_loop_entry_run_from_start(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        exit_contract: EffectGraphPreparedExitContract,
        start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart,
        current_execution_already_guarded: bool,
        poll_loop_entry_shape_already_supported: bool,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || run_contract.max_cycle_count() == 0
            || (!poll_loop_entry_shape_already_supported
                && (run_contract.execution_mode() != ArmExecutionMode::Thumb
                    || run_contract.op_count() != 2
                    || direct_memory_payload.op_count() != 2
                    || direct_memory_payload.memory_op_count() != 1
                    || direct_memory_payload.memory_op_offset() != 0
                    || direct_memory_payload.register_op_start_offset() != 0
                    || !exit_contract.has_dynamic_exit()
                    || !memory_effect_layout.is_known()
                    || memory_effect_layout.is_block_effect()
                    || !memory_effect_layout.is_read_effect()
                    || memory_effect_layout.is_write_effect()
                    || memory_effect_layout.transfer_count() != 1))
        {
            return Ok(None);
        }

        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Ok(None);
        };
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return Ok(None);
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(None),
        };
        let compare_effect = match direct_memory_payload.register_ops().op(0) {
            GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(ThumbDataProcessingEffect::CompareImmediate { register_index, immediate }) => {
                if register_index != usize::from(data_register_index) {
                    return Ok(None);
                }
                ThumbDataProcessingEffect::CompareImmediate { register_index, immediate }
            }
            _ => return Ok(None),
        };
        let taken_program_counter = u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0);
        if taken_program_counter != run_contract.instruction_address().wrapping_add(4) {
            return Ok(None);
        }
        let expected_current_instruction_address = run_contract.instruction_address().wrapping_add(match start {
            GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry => 0,
            GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail => 2,
            GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail => 4,
        });
        if prepared_direct_memory_backend_should_validate_current_execution(current_execution_already_guarded) {
            let current_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
            if current_execution_source.execution_mode() != ArmExecutionMode::Thumb
                || current_execution_source.instruction_address() != expected_current_instruction_address
            {
                self.record_prepared_direct_memory_runtime_guard(
                    run_contract,
                    GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CurrentExecutionMismatch,
                    None,
                );
                return Ok(None);
            }
        }

        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut first_load_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if first_load_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), expected_current_instruction_address);
        }

        let mut working_register_file = self.arm7tdmi_register_file.clone();
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        let mut pending_same_entry_terminal_branch_exit = None;
        let mut start_for_iteration = start;

        let terminal_branch_exit = loop {
            if !prepared_direct_memory_self_loop_has_continuation_budget(total_cycle_count, run_contract.max_cycle_count()) {
                if executed_instruction_count == 0 {
                    self.record_prepared_direct_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                        None,
                    );
                    return Ok(None);
                }
                break pending_same_entry_terminal_branch_exit;
            }
            if start_for_iteration == GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry {
                let source_base_address = working_register_file.read_register(usize::from(source_base_register_index))?;
                let data_address = source_base_address.wrapping_add(memory_effect_layout.source_start_offset());
                if data_address != access_width.aligned_address(data_address) {
                    self.record_prepared_direct_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::UnalignedAddress,
                        Some(data_address),
                    );
                    return Ok(None);
                }
                let load_instruction_address = run_contract.instruction_address_for_op_index(0)?;
                let load_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(0)?;
                let load_timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                    first_load_fetch_kind,
                    load_instruction_address,
                    load_timing_plan,
                    load_timing_plan.access_width(),
                    data_address,
                    access_width,
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let load_cycle_count = load_timing_outcome.total_cycle_count();
                if load_cycle_count == 0 {
                    return Err(DolrusError::new(
                        "gba machine prepared Thumb poll loop direct-memory load recorded a zero-cycle instruction",
                    ));
                }
                let next_total_cycle_count = total_cycle_count
                    .checked_add(load_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb poll loop load cycle count overflowed"))?;
                if next_total_cycle_count > run_contract.max_cycle_count() {
                    if executed_instruction_count == 0 {
                        self.record_prepared_direct_memory_runtime_cycle_floor(&run_contract, load_cycle_count);
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                            Some(data_address),
                        );
                        return Ok(None);
                    }
                    break pending_same_entry_terminal_branch_exit;
                }
                let Some(load_surface) = self
                    .memory_map
                    .direct_safe_load_surface(data_address, access_width)?
                else {
                    self.record_prepared_direct_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceUnavailable,
                        Some(data_address),
                    );
                    return Ok(None);
                };
                if !prepared_direct_memory_load_surface_is_runtime_quiet(load_surface, self.dma_controller.pending_channel().is_some()) {
                    self.record_prepared_direct_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceRuntimeEventful,
                        Some(data_address),
                    );
                    return Ok(None);
                }
                let loaded_value = self
                    .memory_map
                    .load_direct_safe_value(load_surface, access_width)?;
                working_register_file.write_register(usize::from(data_register_index), loaded_value)?;
                advance_program_counter_for_sequential_execution(&mut working_register_file, run_contract.execution_mode())?;
                total_cycle_count = next_total_cycle_count;
                game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                pending_same_entry_terminal_branch_exit = None;
            }

            if start_for_iteration != GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail {
                let compare_instruction_address = run_contract.instruction_address_for_op_index(1)?;
                let compare_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(1)?;
                let compare_fetch_kind = if start_for_iteration == GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail {
                    first_load_fetch_kind
                } else {
                    GbaMachineArm7tdmiFetchKind::Sequential
                };
                let compare_timing_outcome = register_only_materialized_instruction_timing_outcome(
                    compare_fetch_kind,
                    compare_instruction_address,
                    compare_timing_plan,
                    game_pak_prefetch_state,
                    timing_surface,
                    0,
                )?;
                let compare_cycle_count = compare_timing_outcome.total_cycle_count();
                if compare_cycle_count == 0 {
                    return Err(DolrusError::new(
                        "gba machine prepared Thumb poll loop compare recorded a zero-cycle instruction",
                    ));
                }
                let next_total_cycle_count = total_cycle_count
                    .checked_add(compare_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb poll loop compare cycle count overflowed"))?;
                if next_total_cycle_count > run_contract.max_cycle_count() {
                    if executed_instruction_count == 0 {
                        self.record_prepared_direct_memory_runtime_cycle_floor(&run_contract, compare_cycle_count);
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                            None,
                        );
                        return Ok(None);
                    }
                    break pending_same_entry_terminal_branch_exit;
                }
                compare_effect.apply(&mut working_register_file)?;
                advance_program_counter_for_sequential_execution(&mut working_register_file, run_contract.execution_mode())?;
                total_cycle_count = next_total_cycle_count;
                game_pak_prefetch_state = compare_timing_outcome.game_pak_prefetch_state();
                executed_instruction_count = executed_instruction_count.saturating_add(1);

                let actual_exit_address = working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
                if actual_exit_address != run_contract.static_exit_program_counter() {
                    self.record_prepared_direct_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StaticExitMismatch,
                        Some(actual_exit_address),
                    );
                    return Ok(None);
                }
            }
            let terminal_branch_exit = if total_cycle_count < run_contract.max_cycle_count() {
                let terminal_fetch_kind = if start_for_iteration == GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail {
                    first_load_fetch_kind
                } else {
                    GbaMachineArm7tdmiFetchKind::Sequential
                };
                Self::try_execute_prepared_thumb_terminal_branch_exit_at_op_index(
                    run_contract,
                    exit_contract,
                    2,
                    terminal_fetch_kind,
                    &mut working_register_file,
                    game_pak_prefetch_state,
                    timing_surface,
                    total_cycle_count,
                )?
            } else {
                None
            };
            if let Some(terminal_branch_exit) = terminal_branch_exit {
                total_cycle_count = total_cycle_count
                    .checked_add(terminal_branch_exit.cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb poll loop terminal branch cycle count overflowed"))?;
                game_pak_prefetch_state = terminal_branch_exit.game_pak_prefetch_state;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                if working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? == taken_program_counter
                    && prepared_direct_memory_self_loop_has_continuation_budget(total_cycle_count, run_contract.max_cycle_count())
                {
                    pending_same_entry_terminal_branch_exit = Some(terminal_branch_exit);
                    first_load_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
                    start_for_iteration = GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry;
                    continue;
                }
                break Some(terminal_branch_exit);
            }
            if executed_instruction_count == 0 {
                self.record_prepared_direct_memory_runtime_guard(
                    run_contract,
                    GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                    None,
                );
                return Ok(None);
            }
            break pending_same_entry_terminal_branch_exit;
        };

        self.arm7tdmi_register_file = working_register_file;
        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if let Some(terminal_branch_exit) = terminal_branch_exit {
            self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(
                    &mut self.memory_map,
                    run_contract.execution_mode(),
                    run_contract.instruction_address_for_op_index(1)?,
                );
        }
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory);
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_composed_direct_memory_layout_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
        exit_contract: EffectGraphPreparedExitContract,
        supports_thumb_direct_memory_poll_loop: bool,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if direct_memory_payload_route == GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None {
            return Ok(None);
        }
        if supports_thumb_direct_memory_poll_loop {
            return self.try_execute_prepared_static_known_thumb_direct_memory_poll_loop_entry_run(
                run_contract,
                memory_effect_layout,
                direct_memory_payload,
                exit_contract,
            );
        }
        if prepared_static_thumb_direct_memory_poll_loop_entry_is_supported(run_contract, memory_effect_layout, direct_memory_payload, exit_contract) {
            return self.try_execute_prepared_static_thumb_direct_memory_poll_loop_entry_run(
                run_contract,
                memory_effect_layout,
                direct_memory_payload,
                exit_contract,
            );
        }
        match direct_memory_payload_route {
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None => unreachable!("handled above"),
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::OpcodeDirect => {
                return self.try_execute_prepared_static_opcode_direct_memory_effect_block_entry_run(run_contract, direct_memory_payload, exit_contract);
            }
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::LayoutSingleMemoryOp => {}
        }
        if self.execution_diagnostics_enabled()
            || run_contract.max_cycle_count() == 0
            || direct_memory_payload.op_count() == 0
            || direct_memory_payload.op_count() != run_contract.op_count()
            || direct_memory_payload.memory_op_offset() >= direct_memory_payload.op_count()
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || memory_effect_layout.transfer_count() != 1
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
        {
            return Ok(None);
        }
        let register_ops = direct_memory_payload.register_ops();
        if direct_memory_payload.register_op_start_offset() != 0
            || register_ops
                .op_count()
                .saturating_add(direct_memory_payload.memory_op_count())
                != direct_memory_payload.op_count()
        {
            return Ok(None);
        }
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return Ok(None);
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(None),
        };
        if !run_contract.validate_current_execution(self)? {
            self.record_prepared_direct_memory_runtime_guard(
                run_contract,
                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CurrentExecutionMismatch,
                None,
            );
            return Ok(None);
        }

        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let initial_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut working_register_file = None;
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        let mut last_instruction_address = run_contract.instruction_address();
        let mut requires_post_instruction_dma_service = false;
        let mut requires_runtime_flush_after_store = false;
        let mut audio_mmio_replay_step: Option<GbaMachineArm7tdmiRunAudioMmioReplayStep> = None;
        let mut first_op_fetch_kind = initial_fetch_kind;
        let mut pending_same_entry_terminal_branch_exit = None;

        if initial_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }
        let terminal_branch_exit = loop {
            let mut completed_body = true;
            for op_offset in 0..usize::from(direct_memory_payload.op_count()) {
                let op_index =
                    u16::try_from(op_offset).map_err(|_| DolrusError::new("gba machine prepared composed direct-memory register op offset exceeded u16"))?;
                let current_instruction_address = run_contract.instruction_address_for_op_index(op_index)?;
                let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(op_index)?;
                let fetch_kind = if op_offset == 0 {
                    first_op_fetch_kind
                } else {
                    GbaMachineArm7tdmiFetchKind::Sequential
                };
                if op_index == direct_memory_payload.memory_op_offset() {
                    let working_register_file = working_register_file.get_or_insert_with(|| self.arm7tdmi_register_file.clone());
                    let data_address = if memory_effect_layout.is_read_effect() {
                        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
                            return Ok(None);
                        };
                        let source_base_address = working_register_file.read_register(usize::from(source_base_register_index))?;
                        source_base_address.wrapping_add(memory_effect_layout.source_start_offset())
                    } else {
                        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
                            return Ok(None);
                        };
                        if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                            return Ok(None);
                        }
                        let destination_base_address = working_register_file.read_register(usize::from(destination_base_register_index))?;
                        destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset())
                    };
                    if data_address != access_width.aligned_address(data_address) {
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::UnalignedAddress,
                            Some(data_address),
                        );
                        return Ok(None);
                    }

                    let instruction_access_width = instruction_fetch_timing_plan.access_width();
                    let mut timing_outcome = if memory_effect_layout.is_read_effect() {
                        direct_safe_load_materialized_instruction_timing_outcome(
                            fetch_kind,
                            current_instruction_address,
                            instruction_fetch_timing_plan,
                            instruction_access_width,
                            data_address,
                            access_width,
                            game_pak_prefetch_state,
                            timing_surface,
                        )?
                    } else {
                        direct_safe_store_materialized_instruction_timing_outcome(
                            fetch_kind,
                            current_instruction_address,
                            instruction_fetch_timing_plan,
                            instruction_access_width,
                            data_address,
                            access_width,
                            game_pak_prefetch_state,
                            timing_surface,
                        )?
                    };
                    let instruction_cycle_count = timing_outcome.total_cycle_count();
                    if instruction_cycle_count == 0 {
                        return Err(DolrusError::new(
                            "gba machine prepared composed direct-memory recorded a zero-cycle memory instruction",
                        ));
                    }
                    let next_total_cycle_count = total_cycle_count
                        .checked_add(instruction_cycle_count)
                        .ok_or_else(|| DolrusError::new("gba machine prepared composed direct-memory cycle count overflowed"))?;
                    if next_total_cycle_count > run_contract.max_cycle_count() {
                        if executed_instruction_count == 0 {
                            self.record_prepared_direct_memory_runtime_cycle_floor(&run_contract, instruction_cycle_count);
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                                Some(data_address),
                            );
                            return Ok(None);
                        }
                        completed_body = false;
                        break;
                    }

                    if memory_effect_layout.is_read_effect() {
                        let Some(load_surface) = self
                            .memory_map
                            .direct_safe_load_surface(data_address, access_width)?
                        else {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceUnavailable,
                                Some(data_address),
                            );
                            return Ok(None);
                        };
                        if !prepared_direct_memory_load_surface_is_runtime_quiet(load_surface, self.dma_controller.pending_channel().is_some()) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceRuntimeEventful,
                                Some(data_address),
                            );
                            return Ok(None);
                        }
                        let loaded_value = self
                            .memory_map
                            .load_direct_safe_value(load_surface, access_width)?;
                        working_register_file.write_register(usize::from(data_register_index), loaded_value)?;
                    } else {
                        let store_value = working_register_file.read_register(usize::from(data_register_index))?;
                        let Some(store_execution) = self.try_store_prepared_direct_memory_value(
                            data_address,
                            access_width,
                            store_value,
                            fetch_kind,
                            current_instruction_address,
                            instruction_fetch_timing_plan,
                            run_contract.execution_mode(),
                            game_pak_prefetch_state,
                        )?
                        else {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable,
                                Some(data_address),
                            );
                            return Ok(None);
                        };
                        if let Some(materialized_timing_outcome) = store_execution.materialized_timing_outcome {
                            if materialized_timing_outcome.total_cycle_count() != instruction_cycle_count {
                                return Err(DolrusError::new(
                                    "gba machine prepared composed direct-memory audio store materialized timing differed from planned timing",
                                ));
                            }
                            timing_outcome = materialized_timing_outcome;
                        }
                        if let Some(audio_mmio_replay_plan) = store_execution.audio_mmio_replay_plan {
                            audio_mmio_replay_step = Some(GbaMachineArm7tdmiRunAudioMmioReplayStep::new(
                                audio_mmio_replay_plan,
                                total_cycle_count,
                                instruction_cycle_count,
                            ));
                        }
                        requires_post_instruction_dma_service |= store_execution.requires_post_instruction_dma_service;
                        requires_runtime_flush_after_store |= store_execution.requires_runtime_flush_after_store;
                    }
                    advance_program_counter_for_sequential_execution(&mut *working_register_file, run_contract.execution_mode())?;
                    total_cycle_count = next_total_cycle_count;
                    game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
                    last_instruction_address = current_instruction_address;
                    executed_instruction_count = executed_instruction_count.saturating_add(1);
                    pending_same_entry_terminal_branch_exit = None;
                    if requires_runtime_flush_after_store || requires_post_instruction_dma_service {
                        completed_body = false;
                        break;
                    }
                    continue;
                }

                let register_op_index = if op_index < direct_memory_payload.memory_op_offset() {
                    usize::from(op_index)
                } else {
                    usize::from(op_index.saturating_sub(1))
                };
                let op = register_ops.op(register_op_index);
                let timing_outcome = register_only_materialized_instruction_timing_outcome(
                    fetch_kind,
                    current_instruction_address,
                    instruction_fetch_timing_plan,
                    game_pak_prefetch_state,
                    timing_surface,
                    0,
                )?;
                let instruction_cycle_count = timing_outcome.total_cycle_count();
                if instruction_cycle_count == 0 {
                    return Err(DolrusError::new(
                        "gba machine prepared composed direct-memory register prefix recorded a zero-cycle instruction",
                    ));
                }
                let next_total_cycle_count = total_cycle_count
                    .checked_add(instruction_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared composed direct-memory cycle count overflowed"))?;
                if next_total_cycle_count > run_contract.max_cycle_count() {
                    if executed_instruction_count == 0 {
                        self.record_prepared_direct_memory_runtime_cycle_floor(&run_contract, instruction_cycle_count);
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                            None,
                        );
                        return Ok(None);
                    }
                    completed_body = false;
                    break;
                }

                let working_register_file = working_register_file.get_or_insert_with(|| self.arm7tdmi_register_file.clone());
                match op {
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingImmediate(effect) => {
                        if matches!(
                            effect.apply(&mut *working_register_file)?,
                            ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. }
                        ) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterOpControlFlow,
                                None,
                            );
                            return Ok(None);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingRegister(effect) => {
                        if matches!(
                            effect.apply(&mut *working_register_file)?,
                            ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. }
                        ) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterOpControlFlow,
                                None,
                            );
                            return Ok(None);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(effect) => {
                        effect.apply(&mut *working_register_file)?;
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(effect) => {
                        effect.apply(&mut *working_register_file)?;
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbRegisterOperation(effect) => {
                        let outcome = effect.apply(&mut *working_register_file)?;
                        if matches!(
                            outcome,
                            ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite { .. } | ThumbRegisterOperationExecutionOutcome::BranchTaken { .. }
                        ) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterOpControlFlow,
                                None,
                            );
                            return Ok(None);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::None => {
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterPayloadEmptyOp,
                            None,
                        );
                        return Ok(None);
                    }
                }
                advance_program_counter_for_sequential_execution(&mut *working_register_file, run_contract.execution_mode())?;

                total_cycle_count = next_total_cycle_count;
                game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
                last_instruction_address = current_instruction_address;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                pending_same_entry_terminal_branch_exit = None;
            }
            let Some(working_register_file) = working_register_file.as_mut() else {
                return Ok(None);
            };
            let actual_exit_address = working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if completed_body && actual_exit_address != run_contract.static_exit_program_counter() {
                self.record_prepared_direct_memory_runtime_guard(
                    run_contract,
                    GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StaticExitMismatch,
                    Some(actual_exit_address),
                );
                if memory_effect_layout.is_read_effect() {
                    return Ok(None);
                }
                if !self.arm7tdmi_instruction_runtime_state.is_idle() {
                    self.arm7tdmi_instruction_runtime_state.reset();
                }
                self.arm7tdmi_register_file = working_register_file.clone();
                self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
                self.arm7tdmi_next_instruction_fetch_is_sequential = true;
                self.arm7tdmi_sequential_fetch_queue
                    .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory,
                    );
                if let Some(audio_mmio_replay_step) = audio_mmio_replay_step {
                    return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                        total_cycle_count,
                        executed_instruction_count,
                        None,
                        audio_mmio_replay_step,
                    )));
                }
                if requires_post_instruction_dma_service {
                    return Ok(Some(
                        GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_suppressing_runtime_boundary_flush_and_post_instruction_dma_service(
                            total_cycle_count,
                            executed_instruction_count,
                            None,
                        ),
                    ));
                }
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_suppressing_runtime_boundary_flush(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }
            let terminal_branch_exit = if completed_body {
                match run_contract.execution_mode() {
                    ArmExecutionMode::Arm => Self::try_execute_prepared_arm_terminal_branch_exit(
                        run_contract,
                        exit_contract,
                        working_register_file,
                        game_pak_prefetch_state,
                        timing_surface,
                        total_cycle_count,
                    )?,
                    ArmExecutionMode::Thumb => Self::try_execute_prepared_thumb_terminal_branch_exit(
                        run_contract,
                        exit_contract,
                        working_register_file,
                        game_pak_prefetch_state,
                        timing_surface,
                        total_cycle_count,
                    )?,
                }
            } else {
                None
            };
            if let Some(terminal_branch_exit) = terminal_branch_exit {
                total_cycle_count = total_cycle_count
                    .checked_add(terminal_branch_exit.cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared composed direct-memory terminal branch cycle count overflowed"))?;
                game_pak_prefetch_state = terminal_branch_exit.game_pak_prefetch_state;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                let taken_program_counter = u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0);
                let same_entry_taken_program_counter = run_contract
                    .instruction_address()
                    .wrapping_add(match run_contract.execution_mode() {
                        ArmExecutionMode::Arm => 8,
                        ArmExecutionMode::Thumb => 4,
                    });
                if memory_effect_layout.is_read_effect()
                    && !requires_runtime_flush_after_store
                    && !requires_post_instruction_dma_service
                    && working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? == taken_program_counter
                    && taken_program_counter == same_entry_taken_program_counter
                    && prepared_direct_memory_self_loop_has_continuation_budget(total_cycle_count, run_contract.max_cycle_count())
                {
                    pending_same_entry_terminal_branch_exit = Some(terminal_branch_exit);
                    first_op_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
                    continue;
                }
            }
            break terminal_branch_exit.or(pending_same_entry_terminal_branch_exit);
        };

        let Some(working_register_file) = working_register_file else {
            return Ok(None);
        };

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }

        self.arm7tdmi_register_file = working_register_file;
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if let Some(terminal_branch_exit) = terminal_branch_exit {
            self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);
        }
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory);
        if requires_runtime_flush_after_store {
            if let Some(audio_mmio_replay_step) = audio_mmio_replay_step {
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                    audio_mmio_replay_step,
                )));
            }
            return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(
                total_cycle_count,
                executed_instruction_count,
                None,
            )));
        }
        if requires_post_instruction_dma_service {
            return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(
                total_cycle_count,
                executed_instruction_count,
                None,
            )));
        }
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || run_contract.max_cycle_count() == 0
            || run_contract.op_count() != 1
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || memory_effect_layout.transfer_count() != 1
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
        {
            return Ok(None);
        }
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return Ok(None);
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(None),
        };
        if !run_contract.validate_current_execution(self)? {
            return Ok(None);
        }

        let is_read_effect = memory_effect_layout.is_read_effect();
        let data_address = if is_read_effect {
            let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
                return Ok(None);
            };
            let source_base_address = self
                .arm7tdmi_register_file
                .read_register(usize::from(source_base_register_index))?;
            source_base_address.wrapping_add(memory_effect_layout.source_start_offset())
        } else {
            let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
                return Ok(None);
            };
            if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return Ok(None);
            }
            let destination_base_address = self
                .arm7tdmi_register_file
                .read_register(usize::from(destination_base_register_index))?;
            destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset())
        };
        if data_address != access_width.aligned_address(data_address) {
            return Ok(None);
        }

        let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(0)?;
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut timing_outcome = if is_read_effect {
            direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                run_contract.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        } else {
            direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                run_contract.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        };
        let instruction_cycle_count = timing_outcome.total_cycle_count();
        if instruction_cycle_count == 0 {
            return Ok(None);
        }
        if instruction_cycle_count > run_contract.max_cycle_count() {
            self.record_prepared_direct_memory_runtime_cycle_floor(&run_contract, instruction_cycle_count);
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }

        let loaded_value = if is_read_effect {
            let Some(load_surface) = self
                .memory_map
                .direct_safe_load_surface(data_address, access_width)?
            else {
                return Ok(None);
            };
            if !prepared_direct_memory_load_surface_is_runtime_quiet(load_surface, self.dma_controller.pending_channel().is_some()) {
                return Ok(None);
            }
            let loaded_value = self
                .memory_map
                .load_direct_safe_value(load_surface, access_width)?;
            Some(loaded_value)
        } else {
            let stored_value = self
                .arm7tdmi_register_file
                .read_register(usize::from(data_register_index))?;
            let Some(store_execution) = self.try_store_prepared_direct_memory_value(
                data_address,
                access_width,
                stored_value,
                fetch_kind,
                run_contract.instruction_address(),
                instruction_fetch_timing_plan,
                run_contract.execution_mode(),
                game_pak_prefetch_state,
            )?
            else {
                return Ok(None);
            };
            if let Some(materialized_timing_outcome) = store_execution.materialized_timing_outcome {
                if materialized_timing_outcome.total_cycle_count() != timing_outcome.total_cycle_count() {
                    return Err(DolrusError::new(
                        "gba machine prepared direct-memory audio store materialized timing differed from planned timing",
                    ));
                }
                timing_outcome = materialized_timing_outcome;
            }
            if store_execution.requires_runtime_flush_after_store || store_execution.requires_post_instruction_dma_service {
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
                self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
                self.arm7tdmi_next_instruction_fetch_is_sequential = true;
                self.arm7tdmi_sequential_fetch_queue
                    .advance_after_sequential_execution(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
                run_contract.validate_static_exit(self, "prepared direct-memory")?;
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(1, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory);
                if let Some(audio_mmio_replay_plan) = store_execution.audio_mmio_replay_plan {
                    return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                        timing_outcome.total_cycle_count(),
                        1,
                        None,
                        GbaMachineArm7tdmiRunAudioMmioReplayStep::new(audio_mmio_replay_plan, 0, timing_outcome.total_cycle_count()),
                    )));
                }
                if store_execution.requires_post_instruction_dma_service {
                    return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(
                        timing_outcome.total_cycle_count(),
                        1,
                        None,
                    )));
                }
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(
                    timing_outcome.total_cycle_count(),
                    1,
                    None,
                )));
            }
            None
        };
        if let Some(loaded_value) = loaded_value {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                .wrapping_add(run_contract.execution_mode().instruction_width_bytes());
            if actual_exit_address != run_contract.static_exit_program_counter() {
                self.record_prepared_direct_memory_runtime_guard(
                    run_contract,
                    GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StaticExitMismatch,
                    Some(actual_exit_address),
                );
                return Ok(None);
            }
            self.arm7tdmi_register_file
                .write_register(usize::from(data_register_index), loaded_value)?;
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
        } else {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
        }
        let mut game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());

        run_contract.validate_static_exit(self, "prepared direct-memory")?;
        let mut total_cycle_count = timing_outcome.total_cycle_count();
        let mut executed_instruction_count = 1u32;
        let terminal_branch_exit = if exit_contract.has_dynamic_exit() {
            match run_contract.execution_mode() {
                ArmExecutionMode::Arm => Self::try_execute_prepared_arm_terminal_branch_exit(
                    run_contract,
                    exit_contract,
                    &mut self.arm7tdmi_register_file,
                    game_pak_prefetch_state,
                    timing_surface,
                    total_cycle_count,
                )?,
                ArmExecutionMode::Thumb => Self::try_execute_prepared_thumb_terminal_branch_exit(
                    run_contract,
                    exit_contract,
                    &mut self.arm7tdmi_register_file,
                    game_pak_prefetch_state,
                    timing_surface,
                    total_cycle_count,
                )?,
            }
        } else {
            None
        };
        if let Some(terminal_branch_exit) = terminal_branch_exit {
            total_cycle_count = total_cycle_count
                .checked_add(terminal_branch_exit.cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared direct-memory terminal branch cycle count overflowed"))?;
            game_pak_prefetch_state = terminal_branch_exit.game_pak_prefetch_state;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
            self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory);
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }

    fn try_execute_prepared_static_opcode_direct_memory_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || run_contract.max_cycle_count() == 0
            || direct_memory_payload.op_count() == 0
            || direct_memory_payload.op_count() != run_contract.op_count()
            || direct_memory_payload.memory_op_count() == 0
            || direct_memory_payload.register_op_start_offset() != 0
        {
            return Ok(None);
        }
        if !run_contract.validate_current_execution(self)? {
            self.record_prepared_direct_memory_runtime_guard(
                run_contract,
                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CurrentExecutionMismatch,
                None,
            );
            return Ok(None);
        }

        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let initial_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut working_register_file = None;
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        let mut last_instruction_address = run_contract.instruction_address();
        let mut requires_post_instruction_dma_service = false;
        let mut requires_runtime_flush_after_store = false;
        let mut executed_store_effect = false;
        let mut audio_mmio_replay_step: Option<GbaMachineArm7tdmiRunAudioMmioReplayStep> = None;
        let mut first_op_fetch_kind = initial_fetch_kind;
        let mut pending_same_entry_terminal_branch_exit = None;

        if initial_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }

        let terminal_branch_exit = loop {
            let mut completed_body = true;
            let mut register_op_offset = 0usize;
            for op_offset in 0..usize::from(direct_memory_payload.op_count()) {
                let op_index = u16::try_from(op_offset).map_err(|_| DolrusError::new("gba machine prepared opcode direct-memory op offset exceeded u16"))?;
                let current_instruction_address = run_contract.instruction_address_for_op_index(op_index)?;
                let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(op_index)?;
                let fetch_kind = if op_offset == 0 {
                    first_op_fetch_kind
                } else {
                    GbaMachineArm7tdmiFetchKind::Sequential
                };

                if direct_memory_payload.is_memory_op_offset(op_index) {
                    let (base_register_index, data_register_index, address_offset, pre_index, writeback, access_width, is_read_effect, load_transform) =
                        match run_contract.execution_mode() {
                            ArmExecutionMode::Arm => {
                                let opcode_bits = self
                                    .memory_map
                                    .load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Word)?;
                                let Some(opcode) = prepared_arm_direct_memory_opcode(opcode_bits) else {
                                    self.record_prepared_direct_memory_runtime_guard(
                                        run_contract,
                                        GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::OpcodeShapeUnsupported,
                                        None,
                                    );
                                    return Ok(None);
                                };
                                (
                                    opcode.base_register_index,
                                    opcode.data_register_index,
                                    opcode.offset,
                                    opcode.pre_index,
                                    opcode.writeback,
                                    opcode.access_width,
                                    opcode.is_read_effect,
                                    opcode.load_transform,
                                )
                            }
                            ArmExecutionMode::Thumb => {
                                let opcode_bits = self
                                    .memory_map
                                    .load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)?
                                    as u16;
                                let Some(opcode) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits) else {
                                    self.record_prepared_direct_memory_runtime_guard(
                                        run_contract,
                                        GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::OpcodeShapeUnsupported,
                                        None,
                                    );
                                    return Ok(None);
                                };
                                let (base_register_index, data_register_index, address_offset, operation, load_transform) = match opcode {
                                    Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                                        base_register_index,
                                        data_register_index,
                                        immediate_offset,
                                        operation,
                                    } => (
                                        base_register_index,
                                        data_register_index,
                                        PreparedDirectMemoryAddressOffset::Immediate {
                                            value: immediate_offset,
                                            add: true,
                                        },
                                        operation,
                                        PreparedDirectMemoryLoadTransform::None,
                                    ),
                                    Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                                        base_register_index,
                                        offset_register_index,
                                        data_register_index,
                                        operation,
                                    } => (
                                        base_register_index,
                                        data_register_index,
                                        PreparedDirectMemoryAddressOffset::Register {
                                            register_index: offset_register_index,
                                            add: true,
                                        },
                                        operation,
                                        PreparedDirectMemoryLoadTransform::ThumbRegisterOffset,
                                    ),
                                    Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
                                        destination_register_index,
                                        immediate_offset,
                                    } => (
                                        ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                                        destination_register_index,
                                        PreparedDirectMemoryAddressOffset::ThumbLiteral(immediate_offset),
                                        Arm7tdmiThumbLoadStoreOperation::LoadWord,
                                        PreparedDirectMemoryLoadTransform::None,
                                    ),
                                };
                                let (access_width, is_read_effect) = prepared_thumb_load_store_operation_access(operation);
                                (
                                    base_register_index,
                                    data_register_index,
                                    address_offset,
                                    true,
                                    false,
                                    access_width,
                                    is_read_effect,
                                    load_transform,
                                )
                            }
                        };
                    let working_register_file = working_register_file.get_or_insert_with(|| self.arm7tdmi_register_file.clone());
                    let base_address = match address_offset {
                        PreparedDirectMemoryAddressOffset::ThumbLiteral(_) => {
                            working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? & THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK
                        }
                        _ => working_register_file.read_register(base_register_index)?,
                    };
                    let (offset_value, add_offset) = match address_offset {
                        PreparedDirectMemoryAddressOffset::Immediate { value, add } => (value, add),
                        PreparedDirectMemoryAddressOffset::ArmRegister { operand_spec, add } => {
                            (evaluate_arm_shifted_register_operand(&*working_register_file, operand_spec)?.value, add)
                        }
                        PreparedDirectMemoryAddressOffset::Register { register_index, add } => (working_register_file.read_register(register_index)?, add),
                        PreparedDirectMemoryAddressOffset::ThumbLiteral(immediate_offset) => (immediate_offset, true),
                    };
                    let indexed_address = if add_offset {
                        base_address.wrapping_add(offset_value)
                    } else {
                        base_address.wrapping_sub(offset_value)
                    };
                    let data_address = if pre_index { indexed_address } else { base_address };
                    if data_address != access_width.aligned_address(data_address) {
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::UnalignedAddress,
                            Some(data_address),
                        );
                        return Ok(None);
                    }

                    let instruction_access_width = instruction_fetch_timing_plan.access_width();
                    let mut timing_outcome = if is_read_effect {
                        direct_safe_load_materialized_instruction_timing_outcome(
                            fetch_kind,
                            current_instruction_address,
                            instruction_fetch_timing_plan,
                            instruction_access_width,
                            data_address,
                            access_width,
                            game_pak_prefetch_state,
                            timing_surface,
                        )?
                    } else {
                        direct_safe_store_materialized_instruction_timing_outcome(
                            fetch_kind,
                            current_instruction_address,
                            instruction_fetch_timing_plan,
                            instruction_access_width,
                            data_address,
                            access_width,
                            game_pak_prefetch_state,
                            timing_surface,
                        )?
                    };
                    let instruction_cycle_count = timing_outcome.total_cycle_count();
                    if instruction_cycle_count == 0 {
                        return Err(DolrusError::new(
                            "gba machine prepared opcode direct-memory recorded a zero-cycle memory instruction",
                        ));
                    }
                    let next_total_cycle_count = total_cycle_count
                        .checked_add(instruction_cycle_count)
                        .ok_or_else(|| DolrusError::new("gba machine prepared opcode direct-memory cycle count overflowed"))?;
                    if next_total_cycle_count > run_contract.max_cycle_count() {
                        if executed_instruction_count == 0 {
                            self.record_prepared_direct_memory_runtime_cycle_floor(&run_contract, instruction_cycle_count);
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                                Some(data_address),
                            );
                            return Ok(None);
                        }
                        completed_body = false;
                        break;
                    }

                    if is_read_effect {
                        let Some(load_surface) = self
                            .memory_map
                            .direct_safe_load_surface(data_address, access_width)?
                        else {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceUnavailable,
                                Some(data_address),
                            );
                            return Ok(None);
                        };
                        if !prepared_direct_memory_load_surface_is_runtime_quiet(load_surface, self.dma_controller.pending_channel().is_some()) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceRuntimeEventful,
                                Some(data_address),
                            );
                            return Ok(None);
                        }
                        let loaded_value = self
                            .memory_map
                            .load_direct_safe_value(load_surface, access_width)?;
                        let loaded_value = match load_transform {
                            PreparedDirectMemoryLoadTransform::None => loaded_value,
                            PreparedDirectMemoryLoadTransform::ArmHalfwordSigned => {
                                let opcode_bits = self
                                    .memory_map
                                    .load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Word)?;
                                direct_safe_arm_halfword_signed_load_value(opcode_bits, data_address, loaded_value)?
                            }
                            PreparedDirectMemoryLoadTransform::ThumbRegisterOffset => {
                                let opcode_bits = self
                                    .memory_map
                                    .load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)?
                                    as u16;
                                direct_safe_thumb_register_offset_load_value(opcode_bits, loaded_value)
                            }
                        };
                        if writeback {
                            working_register_file.write_register(base_register_index, indexed_address)?;
                        }
                        working_register_file.write_register(data_register_index, loaded_value)?;
                    } else {
                        let mut store_value = working_register_file.read_register(data_register_index)?;
                        if run_contract.execution_mode() == ArmExecutionMode::Arm {
                            store_value = direct_safe_arm_store_value(data_register_index, store_value);
                        }
                        let Some(store_execution) = self.try_store_prepared_direct_memory_value(
                            data_address,
                            access_width,
                            store_value,
                            fetch_kind,
                            current_instruction_address,
                            instruction_fetch_timing_plan,
                            run_contract.execution_mode(),
                            game_pak_prefetch_state,
                        )?
                        else {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable,
                                Some(data_address),
                            );
                            return Ok(None);
                        };
                        if let Some(materialized_timing_outcome) = store_execution.materialized_timing_outcome {
                            if materialized_timing_outcome.total_cycle_count() != instruction_cycle_count {
                                return Err(DolrusError::new(
                                    "gba machine prepared opcode direct-memory audio store materialized timing differed from planned timing",
                                ));
                            }
                            timing_outcome = materialized_timing_outcome;
                        }
                        if let Some(audio_mmio_replay_plan) = store_execution.audio_mmio_replay_plan {
                            audio_mmio_replay_step = Some(GbaMachineArm7tdmiRunAudioMmioReplayStep::new(
                                audio_mmio_replay_plan,
                                total_cycle_count,
                                instruction_cycle_count,
                            ));
                        }
                        requires_post_instruction_dma_service |= store_execution.requires_post_instruction_dma_service;
                        requires_runtime_flush_after_store |= store_execution.requires_runtime_flush_after_store;
                        executed_store_effect = true;
                        if writeback {
                            working_register_file.write_register(base_register_index, indexed_address)?;
                        }
                    }
                    advance_program_counter_for_sequential_execution(&mut *working_register_file, run_contract.execution_mode())?;
                    total_cycle_count = next_total_cycle_count;
                    game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
                    last_instruction_address = current_instruction_address;
                    executed_instruction_count = executed_instruction_count.saturating_add(1);
                    pending_same_entry_terminal_branch_exit = None;
                    if requires_runtime_flush_after_store || requires_post_instruction_dma_service {
                        completed_body = false;
                        break;
                    }
                    continue;
                }

                let op = direct_memory_payload.register_ops().op(register_op_offset);
                let timing_outcome = register_only_materialized_instruction_timing_outcome(
                    fetch_kind,
                    current_instruction_address,
                    instruction_fetch_timing_plan,
                    game_pak_prefetch_state,
                    timing_surface,
                    0,
                )?;
                let instruction_cycle_count = timing_outcome.total_cycle_count();
                if instruction_cycle_count == 0 {
                    return Err(DolrusError::new(
                        "gba machine prepared opcode direct-memory register op recorded a zero-cycle instruction",
                    ));
                }
                let next_total_cycle_count = total_cycle_count
                    .checked_add(instruction_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared opcode direct-memory cycle count overflowed"))?;
                if next_total_cycle_count > run_contract.max_cycle_count() {
                    if executed_instruction_count == 0 {
                        self.record_prepared_direct_memory_runtime_cycle_floor(&run_contract, instruction_cycle_count);
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::CycleBudgetBeforeProgress,
                            None,
                        );
                        return Ok(None);
                    }
                    completed_body = false;
                    break;
                }

                let working_register_file = working_register_file.get_or_insert_with(|| self.arm7tdmi_register_file.clone());
                match op {
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingImmediate(effect) => {
                        if matches!(
                            effect.apply(&mut *working_register_file)?,
                            ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. }
                        ) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterOpControlFlow,
                                None,
                            );
                            return Ok(None);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingRegister(effect) => {
                        if matches!(
                            effect.apply(&mut *working_register_file)?,
                            ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. }
                        ) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterOpControlFlow,
                                None,
                            );
                            return Ok(None);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(effect) => {
                        effect.apply(&mut *working_register_file)?;
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(effect) => {
                        effect.apply(&mut *working_register_file)?;
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbRegisterOperation(effect) => {
                        let outcome = effect.apply(&mut *working_register_file)?;
                        if matches!(
                            outcome,
                            ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite { .. } | ThumbRegisterOperationExecutionOutcome::BranchTaken { .. }
                        ) {
                            self.record_prepared_direct_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterOpControlFlow,
                                None,
                            );
                            return Ok(None);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::None => {
                        self.record_prepared_direct_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::RegisterPayloadEmptyOp,
                            None,
                        );
                        return Ok(None);
                    }
                }
                advance_program_counter_for_sequential_execution(&mut *working_register_file, run_contract.execution_mode())?;

                total_cycle_count = next_total_cycle_count;
                game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
                register_op_offset = register_op_offset.saturating_add(1);
                last_instruction_address = current_instruction_address;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                pending_same_entry_terminal_branch_exit = None;
            }

            let Some(working_register_file) = working_register_file.as_mut() else {
                return Ok(None);
            };
            let actual_exit_address = working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if completed_body && actual_exit_address != run_contract.static_exit_program_counter() {
                self.record_prepared_direct_memory_runtime_guard(
                    run_contract,
                    GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StaticExitMismatch,
                    Some(actual_exit_address),
                );
                if !executed_store_effect {
                    return Ok(None);
                }
                if !self.arm7tdmi_instruction_runtime_state.is_idle() {
                    self.arm7tdmi_instruction_runtime_state.reset();
                }
                self.arm7tdmi_register_file = working_register_file.clone();
                self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
                self.arm7tdmi_next_instruction_fetch_is_sequential = true;
                self.arm7tdmi_sequential_fetch_queue
                    .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory,
                    );
                if let Some(audio_mmio_replay_step) = audio_mmio_replay_step {
                    return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                        total_cycle_count,
                        executed_instruction_count,
                        None,
                        audio_mmio_replay_step,
                    )));
                }
                if requires_post_instruction_dma_service {
                    return Ok(Some(
                        GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_suppressing_runtime_boundary_flush_and_post_instruction_dma_service(
                            total_cycle_count,
                            executed_instruction_count,
                            None,
                        ),
                    ));
                }
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_suppressing_runtime_boundary_flush(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }
            let terminal_branch_exit = if completed_body {
                match run_contract.execution_mode() {
                    ArmExecutionMode::Arm => Self::try_execute_prepared_arm_terminal_branch_exit(
                        run_contract,
                        exit_contract,
                        working_register_file,
                        game_pak_prefetch_state,
                        timing_surface,
                        total_cycle_count,
                    )?,
                    ArmExecutionMode::Thumb => Self::try_execute_prepared_thumb_terminal_branch_exit(
                        run_contract,
                        exit_contract,
                        working_register_file,
                        game_pak_prefetch_state,
                        timing_surface,
                        total_cycle_count,
                    )?,
                }
            } else {
                None
            };
            if let Some(terminal_branch_exit) = terminal_branch_exit {
                total_cycle_count = total_cycle_count
                    .checked_add(terminal_branch_exit.cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared opcode direct-memory terminal branch cycle count overflowed"))?;
                game_pak_prefetch_state = terminal_branch_exit.game_pak_prefetch_state;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                let taken_program_counter = u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0);
                let same_entry_taken_program_counter = run_contract
                    .instruction_address()
                    .wrapping_add(match run_contract.execution_mode() {
                        ArmExecutionMode::Arm => 8,
                        ArmExecutionMode::Thumb => 4,
                    });
                if !executed_store_effect
                    && !requires_runtime_flush_after_store
                    && !requires_post_instruction_dma_service
                    && working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? == taken_program_counter
                    && taken_program_counter == same_entry_taken_program_counter
                    && prepared_direct_memory_self_loop_has_continuation_budget(total_cycle_count, run_contract.max_cycle_count())
                {
                    pending_same_entry_terminal_branch_exit = Some(terminal_branch_exit);
                    first_op_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
                    continue;
                }
            }
            break terminal_branch_exit.or(pending_same_entry_terminal_branch_exit);
        };

        let Some(working_register_file) = working_register_file else {
            return Ok(None);
        };

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }

        self.arm7tdmi_register_file = working_register_file;
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if let Some(terminal_branch_exit) = terminal_branch_exit {
            self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);
        }
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory);
        if requires_runtime_flush_after_store {
            if let Some(audio_mmio_replay_step) = audio_mmio_replay_step {
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                    audio_mmio_replay_step,
                )));
            }
            return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(
                total_cycle_count,
                executed_instruction_count,
                None,
            )));
        }
        if requires_post_instruction_dma_service {
            return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(
                total_cycle_count,
                executed_instruction_count,
                None,
            )));
        }
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }
}
