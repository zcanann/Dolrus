use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode, Arm7tdmiArmLoadStoreExecutionOutcome,
    Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferBaseWriteback,
    Arm7tdmiThumbBlockDataTransferExecutionOutcome, Arm7tdmiThumbBlockDataTransferOpcode, Arm7tdmiThumbLoadStoreExecutionOutcome, Arm7tdmiThumbLoadStoreOpcode,
    Arm7tdmiThumbOpcodeExecutionOutcome, decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::should_execute_arm_opcode;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaControl, GbaDmaTransferTiming};
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailInstructionStep};
use super::arm7tdmi_block_memory_plan::GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies;
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_block_transfer_address::checked_thumb_block_transfer_word_address;
use super::arm7tdmi_block_transfer_execution_plan::{
    GbaMachineArm7tdmiSafeIoArmBaseWriteback, GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan, GbaMachineArm7tdmiSafeIoThumbBlockStorePlan,
    GbaMachineArm7tdmiSafeIoThumbStorePlan, safe_io_arm_register_mask, safe_io_thumb_register_mask,
};
use super::arm7tdmi_decode_cache::CachedDecodedInstruction;
use super::arm7tdmi_direct_safe_memory_operation::{thumb_load_store_operation_access_width, thumb_load_store_operation_is_direct_safe_store};
use super::arm7tdmi_dma_store_target::{GbaMachineArm7tdmiDmaRegisterStoreTarget, dma_halfword_store_target, dma_word_store_target};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_store_value::direct_safe_arm_store_value;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan, direct_safe_store_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_materialized_instruction_timing_outcome,
};
use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind};
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBlockFallbackReason;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_REGISTER_IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
const GBA_IO_REGISTER_IF_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IF_OFFSET as u32;
const GBA_IO_REGISTER_IME_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IME_OFFSET as u32;
const GBA_IO_REGISTER_WAITCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
const GBA_IO_INTERRUPT_MASK: u16 = 0x3FFF;
const GBA_IO_IME_MASK: u16 = 0x0001;

pub(super) const fn interrupt_control_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(
        store_address,
        GBA_IO_REGISTER_IE_ADDRESS | GBA_IO_REGISTER_IF_ADDRESS | GBA_IO_REGISTER_IME_ADDRESS
    )
}

pub(super) const fn interrupt_control_word_store_can_execute_in_active_tail(store_address: u32) -> bool {
    store_address == GBA_IO_REGISTER_IE_ADDRESS
}

pub(super) const fn waitcnt_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    store_address == GBA_IO_REGISTER_WAITCNT_ADDRESS
}

pub(super) fn timer_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(machine_owned_mmio_halfword_kind(store_address), Some(GbaMachineOwnedMmioHalfwordKind::Timer))
}

pub(super) fn timer_word_store_can_execute_in_active_tail(store_address: u32) -> bool {
    let Some(upper_halfword_address) = store_address.checked_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count()) else {
        return false;
    };

    matches!(
        (
            machine_owned_mmio_halfword_kind(store_address),
            machine_owned_mmio_halfword_kind(upper_halfword_address),
        ),
        (Some(GbaMachineOwnedMmioHalfwordKind::Timer), Some(GbaMachineOwnedMmioHalfwordKind::Timer))
    )
}

pub(super) fn audio_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(machine_owned_mmio_halfword_kind(store_address), Some(GbaMachineOwnedMmioHalfwordKind::Audio))
}

pub(super) fn audio_byte_store_can_execute_in_active_tail(store_address: u32) -> bool {
    audio_halfword_store_can_execute_in_active_tail(Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(store_address))
}

pub(super) fn audio_word_store_can_execute_in_active_tail(store_address: u32) -> bool {
    let Some(upper_halfword_address) = store_address.checked_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count()) else {
        return false;
    };

    matches!(
        (
            machine_owned_mmio_halfword_kind(store_address),
            machine_owned_mmio_halfword_kind(upper_halfword_address),
        ),
        (Some(GbaMachineOwnedMmioHalfwordKind::Audio), Some(GbaMachineOwnedMmioHalfwordKind::Audio))
    )
}

pub(super) fn ppu_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(machine_owned_mmio_halfword_kind(store_address), Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
}

pub(super) fn ppu_word_store_can_execute_in_active_tail(store_address: u32) -> bool {
    let Some(upper_halfword_address) = store_address.checked_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count()) else {
        return false;
    };

    let lower_kind = machine_owned_mmio_halfword_kind(store_address);
    let upper_kind = machine_owned_mmio_halfword_kind(upper_halfword_address);
    matches!(
        (lower_kind, upper_kind),
        (Some(GbaMachineOwnedMmioHalfwordKind::Ppu), Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
            | (Some(GbaMachineOwnedMmioHalfwordKind::Ppu), None)
            | (None, Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
    )
}

pub(super) fn safe_io_thumb_store_requires_runtime_flush_after_store(
    store_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    stored_value: u32,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => {
            waitcnt_halfword_store_can_execute_in_active_tail(store_address)
                || timer_halfword_store_can_execute_in_active_tail(store_address)
                || audio_halfword_store_can_execute_in_active_tail(store_address)
                || ppu_halfword_store_can_execute_in_active_tail(store_address)
                || dma_halfword_store_requires_runtime_flush_after_store(store_address, stored_value as u16)
        }
        Arm7tdmiMemoryAccessWidth::Word => {
            timer_word_store_can_execute_in_active_tail(store_address)
                || audio_word_store_can_execute_in_active_tail(store_address)
                || ppu_word_store_can_execute_in_active_tail(store_address)
                || dma_word_store_requires_runtime_flush_after_store(store_address, stored_value)
        }
        Arm7tdmiMemoryAccessWidth::Byte => audio_byte_store_can_execute_in_active_tail(store_address),
    }
}

pub(super) fn safe_io_thumb_store_requires_post_instruction_dma_service(
    store_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    stored_value: u32,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => dma_halfword_store_requires_post_instruction_dma_service(store_address, stored_value as u16),
        Arm7tdmiMemoryAccessWidth::Word => dma_word_store_requires_post_instruction_dma_service(store_address, stored_value),
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

fn dma_halfword_store_requires_post_instruction_dma_service(
    store_address: u32,
    stored_value: u16,
) -> bool {
    let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
        return false;
    };
    if target != GbaMachineArm7tdmiDmaRegisterStoreTarget::Control {
        return false;
    }
    let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() == GbaDmaTransferTiming::Immediate
}

fn dma_word_store_requires_post_instruction_dma_service(
    store_address: u32,
    stored_value: u32,
) -> bool {
    let Some((channel_id, target)) = dma_word_store_target(store_address) else {
        return false;
    };
    if target != GbaMachineArm7tdmiDmaRegisterStoreTarget::Control {
        return false;
    }
    let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() == GbaDmaTransferTiming::Immediate
}

fn dma_halfword_store_requires_runtime_flush_after_store(
    store_address: u32,
    stored_value: u16,
) -> bool {
    let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
        return false;
    };
    if target == GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup {
        return true;
    }
    let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() != GbaDmaTransferTiming::Immediate
}

fn dma_word_store_requires_runtime_flush_after_store(
    store_address: u32,
    stored_value: u32,
) -> bool {
    let Some((channel_id, target)) = dma_word_store_target(store_address) else {
        return false;
    };
    if target == GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup {
        return true;
    }
    let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() != GbaDmaTransferTiming::Immediate
}

impl GbaMachine {
    pub(super) fn execute_safe_io_arm_halfword_store_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(safe_io_store_plan) = self.safe_io_arm_halfword_store_plan_for_active_tail_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let execution_mode = consumed_tail_cursor.execution_mode();
        if execution_mode != ArmExecutionMode::Arm {
            return Err(DolrusError::new("gba machine safe IO ARM halfword store execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction(instruction_address, execution_mode);

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        let store_is_audio = audio_halfword_store_can_execute_in_active_tail(safe_io_store_plan.address);
        let (timing_outcome, audio_mmio_replay_plan) = if store_is_audio {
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
                .store(safe_io_store_plan.address, Arm7tdmiMemoryAccessWidth::Halfword, safe_io_store_plan.stored_value)?;
            (
                execution_context
                    .memory_view
                    .finish_instruction_cycle_counting()?,
                execution_context
                    .memory_view
                    .finish_instruction_audio_mmio_replay_plan(),
            )
        } else {
            self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
            let timing_surface = self.arm7tdmi_timing_surface;
            {
                let mut execution_context = self.begin_arm7tdmi_execution_context();
                execution_context
                    .memory_view
                    .store(safe_io_store_plan.address, Arm7tdmiMemoryAccessWidth::Halfword, safe_io_store_plan.stored_value)?;
            }
            (
                direct_safe_store_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    safe_io_store_plan.address,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    game_pak_prefetch_state,
                    timing_surface,
                )?,
                None,
            )
        };
        if let Some(base_writeback) = safe_io_store_plan.base_writeback {
            self.arm7tdmi_register_file
                .write_register(base_writeback.register_index, base_writeback.value)?;
        }
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            consumed_tail_cursor.next_tail_cursor()
        } else {
            None
        };

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let load_store_outcome = match safe_io_store_plan.base_writeback {
            Some(base_writeback) => Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
                base_register_index: base_writeback.register_index,
                value: base_writeback.value,
            },
            None => Arm7tdmiArmLoadStoreExecutionOutcome::Store,
        };
        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            consumed_tail_cursor.decoded_instruction().raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(load_store_outcome)),
            audio_mmio_replay_plan,
        );
        let active_tail_step = if safe_io_store_plan.requires_runtime_flush_after_store {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(instruction_step, next_tail_cursor)
        } else {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)
        };
        Ok(Some(active_tail_step))
    }

    pub(super) fn execute_safe_io_thumb_store_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(safe_io_store_plan) = self.safe_io_thumb_store_plan_for_active_tail_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let execution_mode = consumed_tail_cursor.execution_mode();
        if execution_mode != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("gba machine safe IO Thumb store execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.execute_safe_io_thumb_store_plan(
            safe_io_store_plan,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            execution_mode,
            consumed_tail_cursor.decoded_instruction().raw_opcode_bits,
            consumed_tail_cursor.next_tail_cursor(),
        )
        .map(Some)
    }

    pub(super) fn execute_safe_io_thumb_store_from_standard_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        if self.execution_diagnostics_enabled() || execution_mode != ArmExecutionMode::Thumb {
            return Ok(None);
        }
        let memory_plan_kind = GbaMachineArm7tdmiBlockMemoryPlanKind::from_cached_decoded_instruction(cached_decoded_instruction);
        let Some(safe_io_store_plan) =
            self.safe_io_thumb_store_plan_for_kind_and_opcode(memory_plan_kind, cached_decoded_instruction.raw_opcode_bits as u16)?
        else {
            return Ok(None);
        };

        let (instruction_step, _) = self
            .execute_safe_io_thumb_store_plan(
                safe_io_store_plan,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                execution_mode,
                cached_decoded_instruction.raw_opcode_bits,
                None,
            )?
            .into_parts();
        Ok(Some(instruction_step))
    }

    fn execute_safe_io_thumb_store_plan(
        &mut self,
        safe_io_store_plan: GbaMachineArm7tdmiSafeIoThumbStorePlan,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        instruction_access_width: Arm7tdmiMemoryAccessWidth,
        execution_mode: ArmExecutionMode,
        raw_opcode_bits: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction(instruction_address, execution_mode);

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        let store_is_audio = match safe_io_store_plan.access_width {
            Arm7tdmiMemoryAccessWidth::Halfword => audio_halfword_store_can_execute_in_active_tail(safe_io_store_plan.address),
            Arm7tdmiMemoryAccessWidth::Word => audio_word_store_can_execute_in_active_tail(safe_io_store_plan.address),
            Arm7tdmiMemoryAccessWidth::Byte => audio_byte_store_can_execute_in_active_tail(safe_io_store_plan.address),
        };
        let (timing_outcome, audio_mmio_replay_plan) = if store_is_audio {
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
                .store(safe_io_store_plan.address, safe_io_store_plan.access_width, safe_io_store_plan.stored_value)?;
            (
                execution_context
                    .memory_view
                    .finish_instruction_cycle_counting()?,
                execution_context
                    .memory_view
                    .finish_instruction_audio_mmio_replay_plan(),
            )
        } else {
            self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
            let timing_surface = self.arm7tdmi_timing_surface;
            {
                let mut execution_context = self.begin_arm7tdmi_execution_context();
                execution_context
                    .memory_view
                    .store(safe_io_store_plan.address, safe_io_store_plan.access_width, safe_io_store_plan.stored_value)?;
            }
            (
                direct_safe_store_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    safe_io_store_plan.address,
                    safe_io_store_plan.access_width,
                    game_pak_prefetch_state,
                    timing_surface,
                )?,
                None,
            )
        };
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let next_tail_cursor = if next_tail_cursor.is_some() && self.active_arm7tdmi_block_cursor_is_active() {
            next_tail_cursor
        } else {
            None
        };

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(Arm7tdmiThumbLoadStoreExecutionOutcome::Store)),
            audio_mmio_replay_plan,
        );
        if safe_io_store_plan.requires_runtime_flush_after_store {
            Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(
                instruction_step,
                next_tail_cursor,
            ))
        } else {
            Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor))
        }
    }

    pub(super) fn execute_safe_io_thumb_block_store_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(block_store_plan) = self.safe_io_thumb_block_store_plan_for_active_tail_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let execution_mode = consumed_tail_cursor.execution_mode();
        if execution_mode != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("gba machine safe IO Thumb block-store execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction(instruction_address, execution_mode);

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        for transfer_index in 0..block_store_plan.register_walk_plan.register_count() {
            let transfer_address = block_store_plan.trusted_transfer_address(transfer_index);
            let register_index = block_store_plan
                .register_walk_plan
                .register_index_at(transfer_index);
            let stored_value = self.arm7tdmi_register_file.read_register(register_index)?;
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value)?;
        }
        self.arm7tdmi_register_file
            .write_register(block_store_plan.base_writeback.register_index, block_store_plan.base_writeback.value)?;
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            consumed_tail_cursor.next_tail_cursor()
        } else {
            None
        };

        let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            block_store_plan.start_address,
            block_store_plan.transfer_word_count,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
                Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                    register_list: block_store_plan.register_list,
                    base_writeback: block_store_plan.base_writeback,
                },
            )),
            None,
        );

        let active_tail_step = if block_store_plan.requires_runtime_flush_after_store {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(instruction_step, next_tail_cursor)
        } else {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)
        };
        Ok(Some(active_tail_step))
    }

    pub(super) fn safe_io_thumb_store_plan_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiSafeIoThumbStorePlan>, DolrusError> {
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Thumb {
            return Ok(None);
        }
        if !matches!(
            active_block_tail_cursor.memory_plan_kind(),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
        ) {
            return Ok(None);
        }
        if self.execution_diagnostics_enabled() || !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        self.safe_io_thumb_store_plan_for_kind_and_opcode(
            active_block_tail_cursor.memory_plan_kind(),
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16,
        )
    }

    fn safe_io_thumb_store_plan_for_kind_and_opcode(
        &self,
        expected_memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        raw_opcode_bits: u16,
    ) -> Result<Option<GbaMachineArm7tdmiSafeIoThumbStorePlan>, DolrusError> {
        if !matches!(
            expected_memory_plan_kind,
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
        ) {
            return Ok(None);
        }
        let (base_register_index, offset_value, data_register_index, operation, dependencies, memory_plan_kind) =
            match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
                Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                    base_register_index,
                    data_register_index,
                    immediate_offset,
                    operation,
                }) => (
                    base_register_index,
                    immediate_offset,
                    data_register_index,
                    operation,
                    GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(safe_io_thumb_register_mask(base_register_index), false),
                    GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset,
                ),
                Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                    base_register_index,
                    offset_register_index,
                    data_register_index,
                    operation,
                }) => {
                    let offset_value = self
                        .arm7tdmi_register_file
                        .read_register(offset_register_index)?;
                    (
                        base_register_index,
                        offset_value,
                        data_register_index,
                        operation,
                        GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(
                            safe_io_thumb_register_mask(base_register_index) | safe_io_thumb_register_mask(offset_register_index),
                            false,
                        ),
                        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset,
                    )
                }
                _ => return Ok(None),
            };
        if memory_plan_kind != expected_memory_plan_kind {
            return Ok(None);
        }
        if !thumb_load_store_operation_is_direct_safe_store(operation) {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let store_address = base_address.wrapping_add(offset_value);
        let access_width = thumb_load_store_operation_access_width(operation);
        let aligned_store_address = access_width.aligned_address(store_address);

        let stored_value = self.arm7tdmi_register_file.read_register(data_register_index)?;
        if !self.safe_io_thumb_store_can_execute_in_active_tail(aligned_store_address, access_width, stored_value)? {
            return Ok(None);
        }

        Ok(Some(GbaMachineArm7tdmiSafeIoThumbStorePlan {
            address: aligned_store_address,
            access_width,
            data_register_index,
            dependencies,
            memory_plan_kind,
            requires_post_instruction_dma_service: safe_io_thumb_store_requires_post_instruction_dma_service(aligned_store_address, access_width, stored_value),
            requires_runtime_flush_after_store: safe_io_thumb_store_requires_runtime_flush_after_store(aligned_store_address, access_width, stored_value),
            stored_value,
        }))
    }

    pub(super) fn safe_io_arm_halfword_store_plan_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan>, DolrusError> {
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !matches!(
            active_block_tail_cursor.memory_plan_kind(),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
        ) {
            return Ok(None);
        }
        if self.execution_diagnostics_enabled() || !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        }) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits)
        else {
            return Ok(None);
        };
        if writeback && base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let (offset_value, dependencies, memory_plan_kind) = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => (
                immediate_offset,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(safe_io_arm_register_mask(base_register_index), false),
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate,
            ),
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => (
                self.arm7tdmi_register_file
                    .read_register(offset_register_index)?,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(
                    safe_io_arm_register_mask(base_register_index) | safe_io_arm_register_mask(offset_register_index),
                    false,
                ),
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset,
            ),
        };
        let indexed_address = if add_offset {
            base_address.wrapping_add(offset_value)
        } else {
            base_address.wrapping_sub(offset_value)
        };
        let store_address = if pre_index { indexed_address } else { base_address };
        if store_address != Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(store_address) {
            return Ok(None);
        }
        let store_is_interrupt_control = interrupt_control_halfword_store_can_execute_in_active_tail(store_address);
        let store_is_audio = audio_halfword_store_can_execute_in_active_tail(store_address);
        if !store_is_interrupt_control && !store_is_audio {
            return Ok(None);
        }

        let stored_value = direct_safe_arm_store_value(
            source_register_index,
            self.arm7tdmi_register_file
                .read_register(source_register_index)?,
        );
        if store_is_interrupt_control && !self.interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(store_address, stored_value as u16)? {
            return Ok(None);
        }
        Ok(Some(GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan {
            address: store_address,
            base_writeback: writeback.then_some(GbaMachineArm7tdmiSafeIoArmBaseWriteback {
                register_index: base_register_index,
                value: indexed_address,
            }),
            dependencies,
            memory_plan_kind,
            requires_runtime_flush_after_store: store_is_audio,
            source_register_index,
            stored_value,
        }))
    }

    pub(super) fn safe_io_thumb_block_store_plan_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiSafeIoThumbBlockStorePlan>, DolrusError> {
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Thumb {
            return Ok(None);
        }
        if active_block_tail_cursor.memory_plan_kind() != GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer {
            return Ok(None);
        }
        if self.execution_diagnostics_enabled() || !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        let Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address: true,
            pre_index: false,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 {
            return Ok(None);
        }

        let start_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }
        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();

        let mut requires_post_instruction_dma_service = false;
        let mut requires_runtime_flush_after_store = false;
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            let register_index = register_walk_plan.register_index_at(transfer_index);
            let stored_value = self.arm7tdmi_register_file.read_register(register_index)?;
            if !self.safe_io_thumb_store_can_execute_in_active_tail(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value)? {
                return Ok(None);
            }
            requires_post_instruction_dma_service |=
                safe_io_thumb_store_requires_post_instruction_dma_service(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value);
            requires_runtime_flush_after_store |=
                safe_io_thumb_store_requires_runtime_flush_after_store(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value);
        }

        Ok(Some(GbaMachineArm7tdmiSafeIoThumbBlockStorePlan {
            base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: start_address.wrapping_add(decoded_block_data_transfer_opcode.transferred_bytes()),
            },
            register_list,
            register_walk_plan,
            requires_post_instruction_dma_service,
            requires_runtime_flush_after_store,
            start_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    pub(in crate::gba_machine) fn interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(
        &self,
        store_address: u32,
        stored_value: u16,
    ) -> Result<bool, DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let mut interrupt_enable = register_bank.interrupt_enable();
        let mut interrupt_request = register_bank.interrupt_request();
        let mut master_interrupt_enable = register_bank.master_interrupt_enable();

        match store_address {
            GBA_IO_REGISTER_IE_ADDRESS => interrupt_enable = stored_value & GBA_IO_INTERRUPT_MASK,
            GBA_IO_REGISTER_IF_ADDRESS => interrupt_request &= !(stored_value & GBA_IO_INTERRUPT_MASK),
            GBA_IO_REGISTER_IME_ADDRESS => master_interrupt_enable = stored_value & GBA_IO_IME_MASK,
            _ => return Ok(false),
        }

        Ok(master_interrupt_enable == 0 || (interrupt_enable & interrupt_request) == 0)
    }

    pub(in crate::gba_machine) fn interrupt_control_word_store_leaves_no_serviceable_pending_irq(
        &self,
        store_address: u32,
        stored_value: u32,
    ) -> Result<bool, DolrusError> {
        if store_address != GBA_IO_REGISTER_IE_ADDRESS {
            return Ok(false);
        }
        let register_bank = self.memory_map.io_register_bank()?;
        let interrupt_enable = (stored_value as u16) & GBA_IO_INTERRUPT_MASK;
        let interrupt_request = register_bank.interrupt_request() & !(((stored_value >> 16) as u16) & GBA_IO_INTERRUPT_MASK);
        let master_interrupt_enable = register_bank.master_interrupt_enable();

        Ok(master_interrupt_enable == 0 || (interrupt_enable & interrupt_request) == 0)
    }

    pub(in crate::gba_machine) fn safe_io_thumb_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        stored_value: u32,
    ) -> Result<bool, DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let stored_halfword = stored_value as u16;
                if interrupt_control_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if ppu_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if waitcnt_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if timer_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if audio_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }

                self.dma_halfword_store_can_execute_in_active_tail(store_address, stored_halfword)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                if interrupt_control_word_store_can_execute_in_active_tail(store_address) {
                    return self.interrupt_control_word_store_leaves_no_serviceable_pending_irq(store_address, stored_value);
                }
                if timer_word_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if audio_word_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if ppu_word_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }

                self.dma_word_store_can_execute_in_active_tail(store_address, stored_value)
            }
            Arm7tdmiMemoryAccessWidth::Byte => Ok(audio_byte_store_can_execute_in_active_tail(store_address)),
        }
    }

    pub(in crate::gba_machine) fn dma_halfword_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        stored_value: u16,
    ) -> Result<bool, DolrusError> {
        if self.dma_controller.pending_channel().is_some() {
            return Ok(false);
        }
        let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
            return Ok(false);
        };
        match target {
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Control => {
                let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
                Ok(!stored_control.enabled()
                    || stored_control.timing() == GbaDmaTransferTiming::Immediate
                    || self.dma_delayed_control_store_can_execute_in_active_tail(channel_id)?)
            }
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup => self.dma_setup_store_can_execute_in_active_tail(channel_id),
        }
    }

    pub(in crate::gba_machine) fn dma_word_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        stored_value: u32,
    ) -> Result<bool, DolrusError> {
        if self.dma_controller.pending_channel().is_some() {
            return Ok(false);
        }
        let Some((channel_id, target)) = dma_word_store_target(store_address) else {
            return Ok(false);
        };

        match target {
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Control => {
                let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
                Ok(!stored_control.enabled()
                    || stored_control.timing() == GbaDmaTransferTiming::Immediate
                    || self.dma_delayed_control_store_can_execute_in_active_tail(channel_id)?)
            }
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup => self.dma_setup_store_can_execute_in_active_tail(channel_id),
        }
    }

    fn dma_setup_store_can_execute_in_active_tail(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        let control = self.dma_channel_control(channel_id)?;
        Ok(!control.enabled() || control.timing() != GbaDmaTransferTiming::Immediate)
    }

    fn dma_delayed_control_store_can_execute_in_active_tail(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        self.dma_channel_is_disabled(channel_id)
    }

    fn dma_channel_is_disabled(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        Ok(!self.dma_channel_control(channel_id)?.enabled())
    }

    fn dma_channel_control(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<GbaDmaControl, DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let control_value = register_bank.read_halfword(u32::from(channel_id.control_register_offset()))?;
        Ok(GbaDmaControl::new(control_value).masked_for_channel(channel_id))
    }
}
