use common_errors::DolrusError;
use common_types::{ArenaHandle, ZeroIsNoneU32};
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode,
    Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode,
    Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation, decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode,
    decode_arm7tdmi_arm_single_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};
use emulation_arm_interpreter::{evaluate_arm_shifted_register_operand, should_execute_arm_opcode};
use emulation_gba_audio::GbaAudioTimerStepChunk;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaControl, GbaDmaTransferTiming};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};
use emulation_gba_ppu::GbaPpuStepOutcome;
use emulation_gba_serial::GbaSerialStepOutcome;
use emulation_gba_timers::{GBA_TIMER_COUNT, GbaTimerId, GbaTimerStepChunk};

use super::arm7tdmi_active_block_tail::{
    GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailInstructionStep, GbaMachineArm7tdmiRunAudioMmioReplayStep,
};
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEntryKind;
use super::arm7tdmi_irq_delivery::{
    arm7tdmi_low_power_state_wake_condition_is_met, consume_arm7tdmi_irq_entry_delay_cycles, service_pending_arm7tdmi_interrupt_request,
    service_pending_arm7tdmi_interrupt_request_if_delay_elapsed, synchronize_arm7tdmi_irq_entry_delay,
};
use super::arm7tdmi_performance_handler_kind::performance_handler_kind;
use super::arm7tdmi_prepared_runtime_window_lease::{GbaMachineArm7tdmiPreparedRuntimeWindowLease, GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind};
use super::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan,
    direct_safe_load_materialized_instruction_timing_outcome, direct_safe_store_materialized_instruction_timing_outcome,
    register_only_materialized_instruction_timing_outcome,
};
use super::audio_dma_request::request_audio_dma_refills as request_special_audio_dma_refills;
use super::audio_mmio_replay::{
    GbaMachineInstructionAudioMmioReplayPlan, GbaMachineInstructionAudioMmioWriteEvent, GbaMachineInstructionAudioMmioWriteKind,
    GbaMachinePendingInstructionAudioMmioReplay, restore_audio_mmio_snapshot,
};
use super::dma_service::GbaMachineDmaServiceSummary;
use super::runtime_deadline_cache::GbaMachineRuntimeDeadlineSource;
use super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionStep;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiBlockFallbackReason, GbaMachineArm7tdmiRejectedProofRuntimeFlushReason, GbaMachineArm7tdmiRejectedProofRuntimeFlushSource,
    GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource,
};
use crate::{
    GbaMachineDmaServiceDiagnostics, GbaMachineDmaServiceTrigger, GbaMachineRuntimeBoundaryDiagnosticReason, GbaMachineStepCollection, GbaMachineStepOutcome,
};

const GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS: u32 = 0x0000_0198;
const GBA_HLE_IRQ_RETURN_OPCODE: u32 = 0xE25E_F004;
const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_INTERRUPT_MASK: u16 = 0x3FFF;
const GBA_IO_IME_MASK: u16 = 0x0001;
const GBA_IO_REGISTER_WAITCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
const GBA_IO_REGISTER_IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
const GBA_IO_REGISTER_IF_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IF_OFFSET as u32;
const GBA_IO_REGISTER_IME_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IME_OFFSET as u32;
const GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT: u16 = 64;

mod active_tail_execution;
mod instruction_audio_mmio_replay;
mod instruction_runtime_proof;
mod prepared_static_span_execution;
mod runtime_hardware;
mod runtime_service;
mod runtime_window;
use self::active_tail_execution::{
    execute_next_runtime_safe_active_block_tail_instruction, execute_runtime_safe_active_block_tail_loop,
    next_active_block_tail_execution_source_from_carried_cursor, try_execute_next_active_block_tail_instruction,
    try_execute_next_trusted_active_block_tail_instruction,
};
use self::instruction_audio_mmio_replay::*;
use self::instruction_runtime_proof::*;
use self::prepared_static_span_execution::*;
use self::runtime_hardware::*;
use self::runtime_service::*;
use self::runtime_window::*;

impl GbaMachine {
    #[cfg(test)]
    #[doc(hidden)]
    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMachineStepOutcome, DolrusError> {
        let mut step_outcome = GbaMachineStepOutcome::default();
        self.step_into(elapsed_cycles, &mut step_outcome)?;
        Ok(step_outcome)
    }

    pub fn step_into(
        &mut self,
        elapsed_cycles: u32,
        step_outcome: &mut GbaMachineStepOutcome,
    ) -> Result<(), DolrusError> {
        self.step_into_with_collection(elapsed_cycles, step_outcome, GbaMachineStepCollection::Full)
    }

    pub fn step_into_with_collection(
        &mut self,
        elapsed_cycles: u32,
        step_outcome: &mut GbaMachineStepOutcome,
        step_collection: GbaMachineStepCollection,
    ) -> Result<(), DolrusError> {
        step_outcome.reset();
        // Keep deadline caching scoped to a single public machine step so host-side setup
        // and tests can freely mutate machine state between step calls without leaving
        // stale cross-step scheduler deadlines behind.
        self.invalidate_all_runtime_deadlines();
        let arm7tdmi_step_summary = execute_arm7tdmi_instruction_budget(self, elapsed_cycles, step_outcome, step_collection)?;
        step_outcome.record_audio_produced_stereo_samples(self.runtime_scratch.runtime_audio_stereo_samples())?;
        let GbaMachineArm7tdmiStepSummary {
            executed_instruction_count,
            hblank_dma_activation_count: arm7tdmi_hblank_dma_activation_count,
            hblank_dma_trigger_count: arm7tdmi_hblank_dma_trigger_count,
            machine_active_cycle_count,
            ppu_runtime_step_outcome,
            serial_step_outcome,
            dma_service_diagnostics: arm7tdmi_dma_service_diagnostics,
            serviced_dma_transfer_count: arm7tdmi_serviced_dma_transfer_count,
            vblank_dma_activation_count: arm7tdmi_vblank_dma_activation_count,
            vblank_dma_trigger_count: arm7tdmi_vblank_dma_trigger_count,
            ..
        } = arm7tdmi_step_summary;
        let ppu_step_outcome = ppu_runtime_step_outcome.ppu_step_outcome;
        let collect_dma_service_diagnostics = step_collection.collect_dma_service_diagnostics();

        if machine_active_cycle_count != 0 && arm7tdmi_step_summary.any_unhandled_timer_irq_delay_overflowed() {
            consume_post_timer_overflow_cycles_if_irq_delay_was_newly_armed(self, &arm7tdmi_step_summary)?;
        }

        let audio_dma_request_summary = if machine_active_cycle_count == 0 {
            GbaMachineAudioDmaRequestSummary::default()
        } else {
            request_audio_dma_refills(self, step_outcome.audio_step_outcome(), collect_dma_service_diagnostics)?
        };
        if audio_dma_request_summary
            .dma_service_summary
            .serviced_transfer_count()
            != 0
        {
            if let Some(first_audio_dma_post_trigger_cycle_count) = audio_dma_request_summary.first_post_trigger_cycle_count.get() {
                consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(self, first_audio_dma_post_trigger_cycle_count)?;
            } else {
                synchronize_arm7tdmi_irq_entry_delay(self)?;
            }
        }
        let hblank_dma_trigger_count = ppu_step_outcome
            .hblank_start_count()
            .checked_sub(arm7tdmi_hblank_dma_trigger_count)
            .ok_or_else(|| DolrusError::new("gba machine exact HBlank DMA trigger accounting exceeded PPU HBlank edge count"))?;
        let (fallback_hblank_dma_activation_count, hblank_dma_service_summary) = if machine_active_cycle_count == 0 {
            (0, GbaMachineDmaServiceSummary::default())
        } else {
            request_dma_timing_and_consume_post_trigger_cycles(
                self,
                GbaDmaTransferTiming::HBlank,
                hblank_dma_trigger_count,
                ppu_runtime_step_outcome.first_hblank_post_edge_cycle_count,
                collect_dma_service_diagnostics,
            )?
        };
        let vblank_dma_trigger_count = ppu_step_outcome
            .vblank_entry_count()
            .checked_sub(arm7tdmi_vblank_dma_trigger_count)
            .ok_or_else(|| DolrusError::new("gba machine exact VBlank DMA trigger accounting exceeded PPU VBlank edge count"))?;
        let (fallback_vblank_dma_activation_count, vblank_dma_service_summary) = if machine_active_cycle_count == 0 {
            (0, GbaMachineDmaServiceSummary::default())
        } else {
            request_dma_timing_and_consume_post_trigger_cycles(
                self,
                GbaDmaTransferTiming::VBlank,
                vblank_dma_trigger_count,
                ppu_runtime_step_outcome.first_vblank_post_edge_cycle_count,
                collect_dma_service_diagnostics,
            )?
        };
        let hblank_dma_activation_count = arm7tdmi_hblank_dma_activation_count
            .checked_add(fallback_hblank_dma_activation_count)
            .ok_or_else(|| DolrusError::new("gba machine HBlank DMA activation count overflowed"))?;
        let vblank_dma_activation_count = arm7tdmi_vblank_dma_activation_count
            .checked_add(fallback_vblank_dma_activation_count)
            .ok_or_else(|| DolrusError::new("gba machine VBlank DMA activation count overflowed"))?;
        let serviced_dma_transfer_count = arm7tdmi_serviced_dma_transfer_count
            .checked_add(
                audio_dma_request_summary
                    .dma_service_summary
                    .serviced_transfer_count(),
            )
            .and_then(|count| count.checked_add(hblank_dma_service_summary.serviced_transfer_count()))
            .and_then(|count| count.checked_add(vblank_dma_service_summary.serviced_transfer_count()))
            .ok_or_else(|| DolrusError::new("gba machine step serviced DMA transfer count overflowed"))?;
        let dma_service_diagnostics = if collect_dma_service_diagnostics {
            let mut dma_service_diagnostics = arm7tdmi_dma_service_diagnostics;
            if audio_dma_request_summary
                .dma_service_summary
                .serviced_transfer_count()
                != 0
            {
                dma_service_diagnostics.accumulate(audio_dma_request_summary.dma_service_summary.diagnostics());
            }
            if hblank_dma_service_summary.serviced_transfer_count() != 0 {
                dma_service_diagnostics.accumulate(hblank_dma_service_summary.diagnostics());
            }
            if vblank_dma_service_summary.serviced_transfer_count() != 0 {
                dma_service_diagnostics.accumulate(vblank_dma_service_summary.diagnostics());
            }
            dma_service_diagnostics
        } else {
            GbaMachineDmaServiceDiagnostics::default()
        };
        let completed_frame_handoff_count = ppu_step_outcome.vblank_entry_count();
        let latest_completed_frame_index = if completed_frame_handoff_count == 0 {
            None
        } else {
            Some(
                self.completed_frame()
                    .ok_or_else(|| DolrusError::new("gba machine step recorded completed frame handoffs without publishing a completed frame snapshot"))?
                    .frame_index(),
            )
        };
        if machine_active_cycle_count != 0 || serviced_dma_transfer_count != 0 {
            synchronize_arm7tdmi_irq_entry_delay(self)?;
        }

        if step_collection.collect_public_ppu_step_outcome() {
            step_outcome.set_ppu_step_outcome(ppu_step_outcome);
        }
        step_outcome.set_serial_step_outcome(serial_step_outcome);
        if let Some(latest_completed_frame_index) = latest_completed_frame_index {
            step_outcome.record_completed_frame_handoffs(completed_frame_handoff_count, latest_completed_frame_index);
        }
        if step_collection.collect_public_step_diagnostics() {
            step_outcome.record_executed_arm7tdmi_instructions(executed_instruction_count);
            for _activation_index in 0..audio_dma_request_summary.activation_count {
                step_outcome.record_special_dma_activation();
            }
            for _activation_index in 0..hblank_dma_activation_count {
                step_outcome.record_hblank_dma_activation();
            }
            for _activation_index in 0..vblank_dma_activation_count {
                step_outcome.record_vblank_dma_activation();
            }
            step_outcome.record_serviced_dma_transfers(serviced_dma_transfer_count);
            step_outcome.record_dma_service_diagnostics(dma_service_diagnostics);
        }

        Ok(())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiStepSummary {
    executed_instruction_count: u32,
    machine_active_cycle_count: u32,
    dma_service_diagnostics: GbaMachineDmaServiceDiagnostics,
    hblank_dma_activation_count: u32,
    hblank_dma_trigger_count: u32,
    ppu_runtime_step_outcome: GbaMachinePpuRuntimeStepOutcome,
    serial_step_outcome: GbaSerialStepOutcome,
    serviced_dma_transfer_count: u32,
    timer_overflow_irq_delay_handled_counts_at_exact_boundary: [u32; GBA_TIMER_COUNT],
    timer_overflow_counts: [u32; GBA_TIMER_COUNT],
    timer_overflow_elapsed_cycle_counts: [ZeroIsNoneU32; GBA_TIMER_COUNT],
    vblank_dma_activation_count: u32,
    vblank_dma_trigger_count: u32,
}

impl GbaMachineArm7tdmiStepSummary {
    fn any_unhandled_timer_irq_delay_overflowed(&self) -> bool {
        GbaTimerId::ALL.iter().any(|timer_id| {
            let timer_index = timer_id.index();
            self.timer_overflow_counts[timer_index] > self.timer_overflow_irq_delay_handled_counts_at_exact_boundary[timer_index]
        })
    }

    fn record_ppu_dma_boundary_summary(
        &mut self,
        ppu_dma_boundary_summary: GbaMachinePpuDmaBoundarySummary,
        collect_dma_service_diagnostics: bool,
    ) -> Result<(), DolrusError> {
        self.hblank_dma_trigger_count = self
            .hblank_dma_trigger_count
            .checked_add(ppu_dma_boundary_summary.hblank_trigger_count)
            .ok_or_else(|| DolrusError::new("gba machine exact HBlank DMA trigger count overflowed"))?;
        self.hblank_dma_activation_count = self
            .hblank_dma_activation_count
            .checked_add(ppu_dma_boundary_summary.hblank_activation_count)
            .ok_or_else(|| DolrusError::new("gba machine exact HBlank DMA activation count overflowed"))?;
        self.vblank_dma_trigger_count = self
            .vblank_dma_trigger_count
            .checked_add(ppu_dma_boundary_summary.vblank_trigger_count)
            .ok_or_else(|| DolrusError::new("gba machine exact VBlank DMA trigger count overflowed"))?;
        self.vblank_dma_activation_count = self
            .vblank_dma_activation_count
            .checked_add(ppu_dma_boundary_summary.vblank_activation_count)
            .ok_or_else(|| DolrusError::new("gba machine exact VBlank DMA activation count overflowed"))?;
        self.serviced_dma_transfer_count = self
            .serviced_dma_transfer_count
            .checked_add(
                ppu_dma_boundary_summary
                    .dma_service_summary
                    .serviced_transfer_count(),
            )
            .ok_or_else(|| DolrusError::new("gba machine exact PPU DMA serviced transfer count overflowed"))?;
        if collect_dma_service_diagnostics
            && ppu_dma_boundary_summary
                .dma_service_summary
                .serviced_transfer_count()
                != 0
        {
            self.dma_service_diagnostics
                .accumulate(ppu_dma_boundary_summary.dma_service_summary.diagnostics());
        }

        Ok(())
    }

    fn first_timer_overflow_post_event_cycle_count(
        &self,
        timer_id: GbaTimerId,
    ) -> Option<u32> {
        self.timer_overflow_elapsed_cycle_counts[timer_id.index()].get()
    }

    fn record_timer_step_chunk(
        &mut self,
        timer_step_chunk: GbaTimerStepChunk,
        timer_overflow_cycle_counts: &[u32],
        active_cycle_count_before_chunk: u32,
        chunk_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for timer_id in GbaTimerId::ALL {
            let timer_index = timer_id.index();
            self.timer_overflow_counts[timer_index] = self.timer_overflow_counts[timer_index]
                .checked_add(timer_step_chunk.overflow_count(timer_id))
                .ok_or_else(|| DolrusError::new("gba machine timer summary overflow count accumulation overflowed"))?;

            if self.timer_overflow_elapsed_cycle_counts[timer_index].is_some() {
                continue;
            }
            let Some(overflow_post_event_cycle_count) = timer_step_chunk
                .overflow_post_event_cycle_counts(timer_overflow_cycle_counts, timer_id)
                .first()
                .copied()
            else {
                continue;
            };
            self.timer_overflow_elapsed_cycle_counts[timer_index].set(elapsed_active_cycle_count_through_event(
                active_cycle_count_before_chunk,
                chunk_active_cycle_count,
                overflow_post_event_cycle_count,
                "gba machine timer summary elapsed overflow cycle count overflowed",
            )?);
        }

        Ok(())
    }

    fn finalize_elapsed_cycle_counts(&mut self) -> Result<(), DolrusError> {
        for elapsed_cycle_count in &mut self.timer_overflow_elapsed_cycle_counts {
            let Some(elapsed_cycle_count_value) = elapsed_cycle_count.get() else {
                continue;
            };
            elapsed_cycle_count.set(
                self.machine_active_cycle_count
                    .checked_sub(elapsed_cycle_count_value)
                    .ok_or_else(|| DolrusError::new("gba machine timer summary elapsed overflow cycle count exceeded total active cycle count"))?,
            );
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineAudioDmaRequestSummary {
    activation_count: u32,
    dma_service_summary: GbaMachineDmaServiceSummary,
    first_post_trigger_cycle_count: ZeroIsNoneU32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachinePpuDmaBoundarySummary {
    dma_service_summary: GbaMachineDmaServiceSummary,
    hblank_activation_count: u32,
    hblank_trigger_count: u32,
    vblank_activation_count: u32,
    vblank_trigger_count: u32,
}

impl GbaMachinePpuDmaBoundarySummary {
    fn is_eventless(self) -> bool {
        self.hblank_activation_count == 0
            && self.hblank_trigger_count == 0
            && self.vblank_activation_count == 0
            && self.vblank_trigger_count == 0
            && self.dma_service_summary.serviced_transfer_count() == 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineRuntimeBoundaryAccumulator {
    recorded_active_cycle_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiInstructionExecutionSource {
    Standard,
    StandardWithPosition(GbaMachineArm7tdmiStandardExecutionSource),
    ActiveBlockTail(GbaMachineArm7tdmiActiveBlockTailCursor),
    TrustedActiveBlockTail(GbaMachineArm7tdmiActiveBlockTailCursor),
    PreparedStaticRegisterBlockEntry {
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
        remaining_op_count: u16,
        static_exit_program_counter: u32,
    },
    PreparedStaticBlockMemoryEntry {
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        remaining_op_count: u16,
        static_exit_program_counter: u32,
    },
    RuntimeSafeActiveBlockTail {
        cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        remaining_op_count: u16,
    },
}

fn prepared_static_min_cycle_budget(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
) -> u32 {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry {
            instruction_address,
            execution_mode,
            execution_block_handle: _,
            remaining_op_count,
            ..
        } => u32::from(remaining_op_count).max(machine.prepared_static_runtime_min_cycle_count_for_execution_address(instruction_address, execution_mode)),
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry {
            instruction_address,
            execution_mode,
            execution_block_handle,
            memory_entry_kind,
            remaining_op_count,
            ..
        } => {
            let payload = machine.prepared_memory_effect_payload_for_execution_address(instruction_address, execution_mode);
            let layout = payload.memory_effect_layout();
            let memory_cycle_floor = if payload.kind() == memory_entry_kind && layout.is_known() {
                if !layout.is_block_effect() && layout.is_read_effect() && layout.is_write_effect() {
                    layout.transfer_count().saturating_mul(8)
                } else if layout.is_block_effect() || layout.is_read_effect() || layout.is_write_effect() {
                    layout.transfer_count()
                } else {
                    0
                }
            } else {
                0
            };
            let direct_memory_first_op_cycle_floor = prepared_static_direct_memory_first_op_cycle_floor(
                machine,
                instruction_address,
                execution_mode,
                execution_block_handle,
                memory_entry_kind,
                payload,
            )
            .unwrap_or(0);
            u32::from(remaining_op_count)
                .saturating_add(memory_cycle_floor)
                .max(direct_memory_first_op_cycle_floor)
                .max(machine.prepared_static_runtime_min_cycle_count_for_execution_address(instruction_address, execution_mode))
        }
        _ => 0,
    }
}

fn prepared_static_direct_memory_first_op_cycle_floor(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    execution_block_handle: ArenaHandle,
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    payload: super::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEffectPayload,
) -> Option<u32> {
    if memory_entry_kind != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory || payload.kind() != memory_entry_kind {
        return None;
    }
    let layout = payload.memory_effect_layout();
    if !layout.is_known() || layout.is_block_effect() {
        return None;
    }

    let execution_block = machine.execution_block_for_execution_block_handle(execution_block_handle);
    let direct_memory_payload = machine.prepared_direct_memory_effect_payload_for_payload_handle(execution_block.prepared_direct_memory_payload_handle());
    if direct_memory_payload.op_count() == 0 || direct_memory_payload.memory_op_count() != 1 {
        return None;
    }

    let instruction_fetch_timing_plan =
        GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::from_address(instruction_address), execution_mode);
    let fetch_kind = if machine.arm7tdmi_next_instruction_fetch_is_sequential {
        GbaMachineArm7tdmiFetchKind::Sequential
    } else {
        GbaMachineArm7tdmiFetchKind::NonSequential
    };
    if direct_memory_payload.memory_op_offset() != 0 {
        let timing_outcome = register_only_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            machine.arm7tdmi_game_pak_prefetch_state,
            machine.arm7tdmi_timing_surface,
            0,
        )
        .ok()?;
        return Some(timing_outcome.total_cycle_count());
    }

    if layout.transfer_count() != 1 {
        return None;
    }
    let is_read = layout.is_read_effect();
    let is_write = layout.is_write_effect();
    if is_read == is_write {
        return None;
    }
    let data_register_index = layout.data_register_index()?;
    if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
        return None;
    }

    let access_width = match layout.access_byte_width() {
        1 => Arm7tdmiMemoryAccessWidth::Byte,
        2 => Arm7tdmiMemoryAccessWidth::Halfword,
        4 => Arm7tdmiMemoryAccessWidth::Word,
        _ => return None,
    };
    let instruction_access_width = instruction_fetch_timing_plan.access_width();
    let (base_register_index, start_offset) = if is_read {
        (layout.source_base_register_index()?, layout.source_start_offset())
    } else {
        let destination_base_register_index = layout.destination_base_register_index()?;
        if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return None;
        }
        (destination_base_register_index, layout.destination_start_offset())
    };
    let data_address = machine
        .arm7tdmi_register_file()
        .read_register(usize::from(base_register_index))
        .ok()?
        .wrapping_add(start_offset);
    if data_address != access_width.aligned_address(data_address) {
        return None;
    }

    let timing_outcome = if is_read {
        direct_safe_load_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            data_address,
            access_width,
            machine.arm7tdmi_game_pak_prefetch_state,
            machine.arm7tdmi_timing_surface,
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
            machine.arm7tdmi_game_pak_prefetch_state,
            machine.arm7tdmi_timing_surface,
        )
        .ok()?
    };
    Some(timing_outcome.total_cycle_count())
}

const fn prepared_static_runtime_window_lease_stop_kind(quiet_window: GbaMachineLocalQuietWindowProof) -> GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind {
    match quiet_window.stopping_reasons {
        Some(stopping_reasons) if stopping_reasons.contains_eventful_runtime_boundary() => {
            GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::HardwareObservableBoundary
        }
        Some(_) => GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::SchedulerDeadline,
        None => GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::RequestCap,
    }
}

impl GbaMachineRuntimeBoundaryAccumulator {
    fn record_serviced_eventless_cycles(
        &mut self,
        active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.recorded_active_cycle_count = self
            .recorded_active_cycle_count
            .checked_add(active_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine runtime recorded active cycle count overflowed"))?;
        Ok(())
    }

    fn record_hardware_boundary_chunk(
        &mut self,
        arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
        step_outcome: &mut GbaMachineStepOutcome,
        chunk: GbaMachineRuntimeHardwareStep,
        timer_overflow_cycle_counts: &[u32],
        step_collection: GbaMachineStepCollection,
        record_full_hardware_chunk_diagnostics: bool,
    ) -> Result<(), DolrusError> {
        let active_cycle_count_before_chunk = self.recorded_active_cycle_count;
        let timer_step_chunk_is_eventless = chunk.timer_step_chunk.is_eventless();
        let audio_step_chunk_is_eventless = chunk.audio_step_chunk.is_eventless();
        let ppu_step_outcome_is_eventless = chunk.ppu_runtime_step_outcome.is_eventless();
        let serial_step_outcome_is_eventless = !chunk.serial_step_outcome.advanced_transfer() && !chunk.serial_step_outcome.transfer_ready_to_finish();

        if !timer_step_chunk_is_eventless {
            arm7tdmi_step_summary.record_timer_step_chunk(
                chunk.timer_step_chunk,
                timer_overflow_cycle_counts,
                active_cycle_count_before_chunk,
                chunk.active_cycle_count,
            )?;
        }
        for timer_id in GbaTimerId::ALL {
            let timer_index = timer_id.index();
            arm7tdmi_step_summary.timer_overflow_irq_delay_handled_counts_at_exact_boundary[timer_index] = arm7tdmi_step_summary
                .timer_overflow_irq_delay_handled_counts_at_exact_boundary[timer_index]
                .checked_add(chunk.timer_overflow_irq_delay_handled_counts_at_exact_boundary[timer_index])
                .ok_or_else(|| DolrusError::new("gba machine exact timer IRQ delay handled overflow count accumulation overflowed"))?;
        }
        if step_collection.collect_public_timer_step_outcome() && !timer_step_chunk_is_eventless {
            step_outcome.record_timer_step_chunk_with_elapsed_cycles(
                chunk.timer_step_chunk,
                timer_overflow_cycle_counts,
                active_cycle_count_before_chunk,
                chunk.active_cycle_count,
            )?;
        }
        if !audio_step_chunk_is_eventless {
            step_outcome.record_audio_step_chunk_summary_with_elapsed_cycles(
                chunk.audio_step_chunk,
                active_cycle_count_before_chunk,
                chunk.active_cycle_count,
            )?;
        }
        if step_collection.collect_runtime_boundary_diagnostics() && record_full_hardware_chunk_diagnostics && !chunk.is_eventless() {
            step_outcome.record_runtime_boundary_hardware_chunk(chunk.active_cycle_count);
            record_runtime_hardware_step_diagnostic_reasons(step_outcome, chunk);
        }
        if !ppu_step_outcome_is_eventless {
            arm7tdmi_step_summary
                .ppu_runtime_step_outcome
                .accumulate_with_elapsed_cycles(chunk.ppu_runtime_step_outcome, active_cycle_count_before_chunk, chunk.active_cycle_count)?;
        }
        if !serial_step_outcome_is_eventless {
            arm7tdmi_step_summary
                .serial_step_outcome
                .accumulate_with_elapsed_cycles(chunk.serial_step_outcome, active_cycle_count_before_chunk, chunk.active_cycle_count)?;
        }
        if !chunk.ppu_dma_boundary_summary.is_eventless() {
            arm7tdmi_step_summary.record_ppu_dma_boundary_summary(chunk.ppu_dma_boundary_summary, step_collection.collect_dma_service_diagnostics())?;
        }
        self.record_serviced_eventless_cycles(chunk.active_cycle_count)
    }

    fn finalize(
        self,
        arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
        step_outcome: &mut GbaMachineStepOutcome,
    ) -> Result<(), DolrusError> {
        let total_active_cycle_count = arm7tdmi_step_summary.machine_active_cycle_count;
        if self.recorded_active_cycle_count != total_active_cycle_count {
            return Err(DolrusError::new(format!(
                "gba machine runtime recorded {} active cycles but the ARM7TDMI step summary reported {total_active_cycle_count}",
                self.recorded_active_cycle_count
            )));
        }

        step_outcome.finalize_elapsed_event_cycle_counts(total_active_cycle_count)?;
        arm7tdmi_step_summary.finalize_elapsed_cycle_counts()?;
        arm7tdmi_step_summary
            .ppu_runtime_step_outcome
            .finalize_elapsed_cycle_counts(total_active_cycle_count)?;
        arm7tdmi_step_summary
            .serial_step_outcome
            .finalize_elapsed_transfer_ready_cycle_count(total_active_cycle_count)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineRuntimeHardwareStep {
    active_cycle_count: u32,
    audio_step_chunk: GbaAudioTimerStepChunk,
    ppu_dma_boundary_summary: GbaMachinePpuDmaBoundarySummary,
    ppu_runtime_step_outcome: GbaMachinePpuRuntimeStepOutcome,
    serial_step_outcome: GbaSerialStepOutcome,
    timer_overflow_irq_delay_handled_counts_at_exact_boundary: [u32; GBA_TIMER_COUNT],
    timer_step_chunk: GbaTimerStepChunk,
}

impl GbaMachineRuntimeHardwareStep {
    fn new(
        active_cycle_count: u32,
        timer_step_chunk: GbaTimerStepChunk,
        audio_step_chunk: GbaAudioTimerStepChunk,
        ppu_runtime_step_outcome: GbaMachinePpuRuntimeStepOutcome,
        serial_step_outcome: GbaSerialStepOutcome,
    ) -> Self {
        Self {
            active_cycle_count,
            audio_step_chunk,
            ppu_dma_boundary_summary: GbaMachinePpuDmaBoundarySummary::default(),
            ppu_runtime_step_outcome,
            serial_step_outcome,
            timer_overflow_irq_delay_handled_counts_at_exact_boundary: [0; GBA_TIMER_COUNT],
            timer_step_chunk,
        }
    }

    fn with_ppu_dma_boundary_summary(
        mut self,
        ppu_dma_boundary_summary: GbaMachinePpuDmaBoundarySummary,
    ) -> Self {
        self.ppu_dma_boundary_summary = ppu_dma_boundary_summary;
        self
    }

    fn with_timer_overflow_irq_delay_handled_counts_at_exact_boundary(
        mut self,
        timer_overflow_irq_delay_handled_counts_at_exact_boundary: [u32; GBA_TIMER_COUNT],
    ) -> Self {
        self.timer_overflow_irq_delay_handled_counts_at_exact_boundary = timer_overflow_irq_delay_handled_counts_at_exact_boundary;
        self
    }

    fn is_eventless(&self) -> bool {
        self.timer_step_chunk.is_eventless()
            && self.audio_step_chunk.is_eventless()
            && self.ppu_dma_boundary_summary.is_eventless()
            && self.ppu_runtime_step_outcome.is_eventless()
            && !self.serial_step_outcome.advanced_transfer()
            && !self.serial_step_outcome.transfer_ready_to_finish()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachinePpuRuntimeStepOutcome {
    first_hblank_post_edge_cycle_count: ZeroIsNoneU32,
    first_vblank_post_edge_cycle_count: ZeroIsNoneU32,
    ppu_step_outcome: GbaPpuStepOutcome,
}

impl GbaMachinePpuRuntimeStepOutcome {
    fn record_ppu_phase_step(
        &mut self,
        ppu_step_outcome: GbaPpuStepOutcome,
        remaining_cycles_after_phase_edge: u32,
    ) {
        if ppu_step_outcome.hblank_start_count() != 0 && self.first_hblank_post_edge_cycle_count.is_none() {
            self.first_hblank_post_edge_cycle_count
                .set(remaining_cycles_after_phase_edge);
        }
        if ppu_step_outcome.vblank_entry_count() != 0 && self.first_vblank_post_edge_cycle_count.is_none() {
            self.first_vblank_post_edge_cycle_count
                .set(remaining_cycles_after_phase_edge);
        }

        self.ppu_step_outcome.accumulate(ppu_step_outcome);
    }

    fn accumulate_with_elapsed_cycles(
        &mut self,
        other: Self,
        active_cycle_count_before_chunk: u32,
        chunk_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if self.first_hblank_post_edge_cycle_count.is_none() {
            if let Some(first_hblank_post_edge_cycle_count) = other.first_hblank_post_edge_cycle_count.get() {
                self.first_hblank_post_edge_cycle_count
                    .set(elapsed_active_cycle_count_through_event(
                        active_cycle_count_before_chunk,
                        chunk_active_cycle_count,
                        first_hblank_post_edge_cycle_count,
                        "gba machine PPU elapsed HBlank cycle count overflowed",
                    )?);
            }
        }
        if self.first_vblank_post_edge_cycle_count.is_none() {
            if let Some(first_vblank_post_edge_cycle_count) = other.first_vblank_post_edge_cycle_count.get() {
                self.first_vblank_post_edge_cycle_count
                    .set(elapsed_active_cycle_count_through_event(
                        active_cycle_count_before_chunk,
                        chunk_active_cycle_count,
                        first_vblank_post_edge_cycle_count,
                        "gba machine PPU elapsed VBlank cycle count overflowed",
                    )?);
            }
        }
        self.ppu_step_outcome.accumulate(other.ppu_step_outcome);

        Ok(())
    }

    fn finalize_elapsed_cycle_counts(
        &mut self,
        total_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if let Some(first_hblank_post_edge_cycle_count) = self.first_hblank_post_edge_cycle_count.get() {
            self.first_hblank_post_edge_cycle_count.set(
                total_active_cycle_count
                    .checked_sub(first_hblank_post_edge_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine PPU elapsed HBlank cycle count exceeded total active cycle count"))?,
            );
        }
        if let Some(first_vblank_post_edge_cycle_count) = self.first_vblank_post_edge_cycle_count.get() {
            self.first_vblank_post_edge_cycle_count.set(
                total_active_cycle_count
                    .checked_sub(first_vblank_post_edge_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine PPU elapsed VBlank cycle count exceeded total active cycle count"))?,
            );
        }

        Ok(())
    }

    fn is_eventless(&self) -> bool {
        self.first_hblank_post_edge_cycle_count.is_none()
            && self.first_vblank_post_edge_cycle_count.is_none()
            && self.ppu_step_outcome.frame_start_count() == 0
            && self.ppu_step_outcome.hblank_start_count() == 0
            && self.ppu_step_outcome.vblank_entry_count() == 0
            && self.ppu_step_outcome.vblank_exit_count() == 0
            && self.ppu_step_outcome.vcounter_match_count() == 0
    }
}

fn execute_arm7tdmi_instruction_budget(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    step_collection: GbaMachineStepCollection,
) -> Result<GbaMachineArm7tdmiStepSummary, DolrusError> {
    let mut arm7tdmi_step_summary = GbaMachineArm7tdmiStepSummary::default();
    machine.runtime_scratch.begin_runtime_step();
    if elapsed_cycles == 0 {
        return Ok(arm7tdmi_step_summary);
    }
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    let collect_public_step_diagnostics = step_collection.collect_public_step_diagnostics();

    synchronize_arm7tdmi_irq_entry_delay(machine)?;

    let overrun_cycle_count = elapsed_cycles.min(machine.arm7tdmi_cycle_overrun);
    machine.arm7tdmi_cycle_overrun -= overrun_cycle_count;
    consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, overrun_cycle_count)?;
    service_overrun_runtime_step_cycles(
        machine,
        machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        overrun_cycle_count,
        step_collection,
    )?;
    service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)?;
    if overrun_cycle_count == elapsed_cycles {
        runtime_boundary_accumulator.finalize(&mut arm7tdmi_step_summary, machine_step_outcome)?;
        return Ok(arm7tdmi_step_summary);
    }
    let mut available_cycles = elapsed_cycles - overrun_cycle_count;

    if matches!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop)) && !arm7tdmi_low_power_state_wake_condition_is_met(machine)? {
        advance_machine_elapsed_cycles(machine, available_cycles)?;
        runtime_boundary_accumulator.finalize(&mut arm7tdmi_step_summary, machine_step_outcome)?;
        return Ok(arm7tdmi_step_summary);
    }

    let collect_dma_service_diagnostics = step_collection.collect_dma_service_diagnostics();
    let pending_dma_service_summary = machine.service_all_pending_dma_transfers_with_trigger_summary_and_diagnostics(
        GbaMachineDmaServiceTrigger::ImmediatePending,
        collect_dma_service_diagnostics,
    )?;
    arm7tdmi_step_summary.serviced_dma_transfer_count = arm7tdmi_step_summary
        .serviced_dma_transfer_count
        .checked_add(pending_dma_service_summary.serviced_transfer_count())
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed before instruction execution"))?;
    if collect_dma_service_diagnostics {
        record_dma_service_summary_diagnostics(&mut arm7tdmi_step_summary, pending_dma_service_summary);
    }
    if !machine.arm7tdmi_execution_enabled {
        advance_machine_elapsed_cycles(machine, available_cycles)?;
        record_low_power_or_idle_machine_cycles(&mut arm7tdmi_step_summary, machine, available_cycles)?;
        let active_cycle_count = active_cycle_count_for_low_power_or_idle_machine(machine, available_cycles);
        service_runtime_step_cycles(
            machine,
            machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
        )?;
        runtime_boundary_accumulator.finalize(&mut arm7tdmi_step_summary, machine_step_outcome)?;
        return Ok(arm7tdmi_step_summary);
    }

    while available_cycles != 0 {
        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()?
            == ArmPrivilegeMode::Irq
        {
            machine.arm7tdmi_low_power_state = None;
        }

        if machine.arm7tdmi_low_power_state.is_some() {
            if low_power_wake_cycles_until_next_runtime_boundary(machine)?.is_none() {
                advance_machine_elapsed_cycles(machine, available_cycles)?;
                record_low_power_or_idle_machine_cycles(&mut arm7tdmi_step_summary, machine, available_cycles)?;
                let active_cycle_count = active_cycle_count_for_low_power_or_idle_machine(machine, available_cycles);
                service_runtime_step_cycles(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    active_cycle_count,
                    step_collection,
                )?;
                break;
            }

            if let Some(remaining_irq_entry_delay_cycle_count) = irq_entry_delay_cycles_until_next_runtime_boundary(machine)? {
                let low_power_irq_delay_deadline_cycle_count = machine
                    .arm7tdmi_irq_entry_delay_remaining_cycles
                    .unwrap_or(remaining_irq_entry_delay_cycle_count)
                    .min(remaining_irq_entry_delay_cycle_count);
                let low_power_irq_delay_cycle_count = low_power_irq_delay_deadline_cycle_count.min(available_cycles);
                consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, low_power_irq_delay_cycle_count)?;
                let mut low_power_irq_entry_deadline_quiet_window = GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(
                    low_power_irq_delay_deadline_cycle_count,
                    GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
                ));
                service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    low_power_irq_delay_cycle_count,
                    step_collection,
                    Some(&mut low_power_irq_entry_deadline_quiet_window),
                    None,
                    Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::LowPowerIrqEntryDeadline),
                )?;
                available_cycles -= low_power_irq_delay_cycle_count;

                if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
                    machine.arm7tdmi_low_power_state = None;
                    continue;
                }
                if machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_some() {
                    break;
                }
            }

            machine.arm7tdmi_low_power_state = None;
            service_pending_arm7tdmi_interrupt_request(machine)?;
        } else {
            synchronize_arm7tdmi_irq_entry_delay(machine)?;
            consume_cycles_until_irq_entry_deadline_if_due(
                machine,
                machine_step_outcome,
                &mut arm7tdmi_step_summary,
                &mut runtime_boundary_accumulator,
                &mut available_cycles,
                step_collection,
            )?;
            if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
                continue;
            }
            if available_cycles == 0 {
                break;
            }
        }

        let mut current_instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(machine)?;
        let mut batched_instruction_runtime_cycle_count = 0;
        let mut batched_instruction_runtime_quiet_window = GbaMachineLocalQuietWindowProof::default();
        let mut batched_prepared_static_runtime_cycle_count = 0;
        let mut prepared_static_runtime_quiet_window = GbaMachineLocalQuietWindowProof::default();
        loop {
            if matches!(
                current_instruction_source,
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
                    | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. }
            ) {
                let prepared_static_attempt = match current_instruction_source {
                    GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry {
                        instruction_address,
                        execution_mode,
                        execution_block_handle,
                        ..
                    } => Some((
                        instruction_address,
                        execution_mode,
                        execution_block_handle,
                        prepared_static_min_cycle_budget(machine, current_instruction_source),
                    )),
                    GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry {
                        instruction_address,
                        execution_mode,
                        execution_block_handle,
                        ..
                    } => Some((
                        instruction_address,
                        execution_mode,
                        execution_block_handle,
                        prepared_static_min_cycle_budget(machine, current_instruction_source),
                    )),
                    _ => None,
                };
                let prepared_static_budget_fits_available_cycles =
                    prepared_static_attempt.is_none_or(|(_, _, _, min_cycle_budget)| available_cycles >= min_cycle_budget);
                if prepared_static_budget_fits_available_cycles {
                    let mut prepared_static_runtime_window =
                        GbaMachineInstructionRuntimeWindow::new(&mut batched_prepared_static_runtime_cycle_count, 0, &mut prepared_static_runtime_quiet_window);
                    prepared_static_runtime_window.open_quiet_window(machine, available_cycles, true)?;
                    let prepared_static_cycle_budget = prepared_static_runtime_window.cycle_budget(available_cycles);
                    let prepared_static_runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region_with_stop_kind(
                        prepared_static_cycle_budget,
                        prepared_static_runtime_window_lease_stop_kind(prepared_static_runtime_window.quiet_window()),
                    );
                    let prepared_run_step =
                        if prepared_static_attempt.is_some_and(|(_, _, _, min_cycle_budget)| prepared_static_cycle_budget < min_cycle_budget) {
                            None
                        } else {
                            if let Some(span_run_contract) = prepared_static_execution_block_span_run_contract_for_instruction_source(
                                machine,
                                current_instruction_source,
                                prepared_static_runtime_window_lease,
                            ) {
                                execute_prepared_static_execution_block_span_run(machine, span_run_contract)?
                            } else {
                                None
                            }
                        };
                    if let Some(prepared_run_step) = prepared_run_step {
                        let run_cycle_count = prepared_run_step.cycle_count();
                        if run_cycle_count == 0 {
                            return Err(DolrusError::new(
                                "gba machine ARM7TDMI timing recorded a zero-cycle prepared static effect block run",
                            ));
                        }
                        arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
                            .executed_instruction_count
                            .checked_add(prepared_run_step.executed_instruction_count())
                            .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during prepared static effect block run"))?;
                        if run_cycle_count > available_cycles {
                            return Err(DolrusError::new("gba machine prepared static effect block exceeded its available cycle budget"));
                        }
                        if !prepared_static_runtime_window.can_batch_cycles(run_cycle_count)? {
                            return Err(DolrusError::new("gba machine prepared static effect block exceeded its runtime window budget"));
                        }
                        let run_requires_runtime_flush_after_read = prepared_run_step.requires_runtime_flush_after_read();
                        let run_requires_post_instruction_dma_service = prepared_run_step.requires_post_instruction_dma_service();
                        let post_instruction_dma_service_summary =
                            if !run_requires_post_instruction_dma_service || machine.dma_controller.pending_channel().is_none() {
                                None
                            } else {
                                Some(machine.service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(
                                    step_collection.collect_dma_service_diagnostics(),
                                )?)
                            };
                        arm7tdmi_step_summary.serviced_dma_transfer_count = arm7tdmi_step_summary
                            .serviced_dma_transfer_count
                            .checked_add(post_instruction_dma_service_summary.map_or(0, GbaMachineDmaServiceSummary::serviced_transfer_count))
                            .ok_or_else(|| {
                                DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed after prepared static effect block run")
                            })?;
                        if step_collection.collect_dma_service_diagnostics()
                            && let Some(post_instruction_dma_service_summary) = post_instruction_dma_service_summary
                        {
                            record_dma_service_summary_diagnostics(&mut arm7tdmi_step_summary, post_instruction_dma_service_summary);
                        }
                        let post_instruction_dma_service_did_work = post_instruction_dma_service_summary.is_some_and(|summary| !summary.matches_idle_summary());
                        let run_audio_mmio_replay_step = prepared_run_step.audio_mmio_replay_step();
                        if run_audio_mmio_replay_step.is_some() || run_requires_runtime_flush_after_read || post_instruction_dma_service_did_work {
                            if prepared_static_runtime_window.has_batched_cycles() {
                                let batched_prepared_static_cycle_count = prepared_static_runtime_window.batched_cycle_count();
                                machine
                                    .arm7tdmi_performance_counters
                                    .record_prepared_static_runtime_batch_flush(batched_prepared_static_cycle_count);
                                consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, batched_prepared_static_cycle_count)?;
                                prepared_static_runtime_window.flush_with_proven_quiet_window(
                                    machine,
                                    machine_step_outcome,
                                    &mut arm7tdmi_step_summary,
                                    &mut runtime_boundary_accumulator,
                                    step_collection,
                                )?;
                            }
                            consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, run_cycle_count)?;
                            if let Some(run_audio_mmio_replay_step) = run_audio_mmio_replay_step {
                                service_prepared_run_audio_mmio_replay_runtime_boundaries(
                                    machine,
                                    machine_step_outcome,
                                    &mut arm7tdmi_step_summary,
                                    &mut runtime_boundary_accumulator,
                                    run_audio_mmio_replay_step,
                                    run_cycle_count,
                                    post_instruction_dma_service_summary,
                                    step_collection,
                                    Some(&mut prepared_static_runtime_quiet_window),
                                )?;
                            } else {
                                prepared_static_runtime_window.service_rejected_cycles_with_proven_quiet_window(
                                    machine,
                                    machine_step_outcome,
                                    &mut arm7tdmi_step_summary,
                                    &mut runtime_boundary_accumulator,
                                    run_cycle_count,
                                    step_collection,
                                    GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::BatchedInstructionRuntime,
                                )?;
                            }
                            available_cycles -= run_cycle_count;
                            break;
                        }
                        prepared_static_runtime_window
                            .record_batched_cycles(run_cycle_count, "gba machine batched prepared static runtime cycle count overflowed")?;
                        available_cycles -= run_cycle_count;
                        let mut can_continue_with_prepared_static_runtime_proof = false;
                        if prepared_static_runtime_window.has_remaining_cycle_budget(available_cycles) {
                            current_instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(machine)?;
                            if matches!(
                                current_instruction_source,
                                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
                                    | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. }
                            ) {
                                #[cfg(test)]
                                {
                                    machine.arm7tdmi_prepared_static_runtime_quiet_window_reuse_count = machine
                                        .arm7tdmi_prepared_static_runtime_quiet_window_reuse_count
                                        .saturating_add(1);
                                }
                                continue;
                            }
                            can_continue_with_prepared_static_runtime_proof = batched_instruction_runtime_cycle_count == 0;
                        }
                        let batched_prepared_static_cycle_count = prepared_static_runtime_window.batched_cycle_count();
                        machine
                            .arm7tdmi_performance_counters
                            .record_prepared_static_runtime_batch_flush(batched_prepared_static_cycle_count);
                        consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, batched_prepared_static_cycle_count)?;
                        prepared_static_runtime_window.flush_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            step_collection,
                        )?;
                        if can_continue_with_prepared_static_runtime_proof {
                            batched_instruction_runtime_quiet_window = prepared_static_runtime_window.quiet_window();
                            if batched_instruction_runtime_quiet_window.cycle_count() != 0 {
                                #[cfg(test)]
                                {
                                    machine.arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count = machine
                                        .arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count
                                        .saturating_add(1);
                                }
                                continue;
                            }
                        }
                        break;
                    } else {
                        if let Some((instruction_address, execution_mode, _, min_cycle_budget)) = prepared_static_attempt
                            && prepared_static_cycle_budget >= min_cycle_budget
                        {
                            machine.record_prepared_static_entry_runtime_reject_for_execution_address(
                                instruction_address,
                                execution_mode,
                                prepared_static_cycle_budget,
                            );
                        }
                        if prepared_static_runtime_window.has_batched_cycles() {
                            let batched_prepared_static_cycle_count = prepared_static_runtime_window.batched_cycle_count();
                            machine
                                .arm7tdmi_performance_counters
                                .record_prepared_static_runtime_batch_flush(batched_prepared_static_cycle_count);
                            consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, batched_prepared_static_cycle_count)?;
                            prepared_static_runtime_window.flush_with_proven_quiet_window(
                                machine,
                                machine_step_outcome,
                                &mut arm7tdmi_step_summary,
                                &mut runtime_boundary_accumulator,
                                step_collection,
                            )?;
                        } else if batched_instruction_runtime_cycle_count == 0 {
                            batched_instruction_runtime_quiet_window = prepared_static_runtime_window.quiet_window();
                        }
                    }
                }
            }

            let cached_decoded_instruction = match current_instruction_source {
                GbaMachineArm7tdmiInstructionExecutionSource::Standard => machine.peek_cached_arm7tdmi_decoded_instruction_for_current_execution()?,
                GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source) => {
                    machine.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?
                }
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. } => {
                    machine.peek_cached_arm7tdmi_decoded_instruction_for_current_execution()?
                }
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. } => {
                    machine.peek_cached_arm7tdmi_decoded_instruction_for_current_execution()?
                }
                GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(cursor)
                | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(cursor)
                | GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { cursor, .. } => Some(cursor.decoded_instruction()),
            };
            let mut cached_decoded_instruction_hint = cached_decoded_instruction;
            let runtime_prebatchable_candidate = instruction_source_is_runtime_prebatchable(current_instruction_source, cached_decoded_instruction);
            let runtime_quiet_window_candidate = instruction_source_can_carry_runtime_quiet_window(current_instruction_source, cached_decoded_instruction)
                || instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(machine, current_instruction_source, cached_decoded_instruction)?
                || instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(machine, current_instruction_source, cached_decoded_instruction)?;
            let mut instruction_runtime_window =
                GbaMachineInstructionRuntimeWindow::new(&mut batched_instruction_runtime_cycle_count, 0, &mut batched_instruction_runtime_quiet_window);
            let current_runtime_quiet_window = instruction_runtime_window.open_quiet_window(machine, available_cycles, runtime_quiet_window_candidate)?;
            let dma_quiet_instruction_source = instruction_source_is_dma_quiet(current_instruction_source, cached_decoded_instruction);
            let thumb_load_store_runtime_flush_diagnostic =
                if collect_public_step_diagnostics && (current_runtime_quiet_window.is_none() || !dma_quiet_instruction_source) {
                    thumb_load_store_runtime_flush_diagnostic(machine, cached_decoded_instruction)?
                } else {
                    None
                };
            let prebatchable_instruction =
                runtime_prebatchable_candidate && current_runtime_quiet_window.is_some_and(instruction_runtime_quiet_window_allows_prebatching);
            if !prebatchable_instruction {
                if instruction_runtime_window.has_batched_cycles() {
                    cached_decoded_instruction_hint = None;
                    current_instruction_source = match current_instruction_source {
                        GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_) => GbaMachineArm7tdmiInstructionExecutionSource::Standard,
                        GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(cursor) => {
                            GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(cursor)
                        }
                        instruction_source => instruction_source,
                    };
                }
                instruction_runtime_window.flush_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    step_collection,
                )?;
            }

            let prepared_effect_block_entry = matches!(
                current_instruction_source,
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
                    | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. }
            );
            let runtime_safe_tail_entry = match current_instruction_source {
                GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { cursor, remaining_op_count }
                    if current_runtime_quiet_window.is_some() && prebatchable_instruction && remaining_op_count != 0 =>
                {
                    Some((cursor, remaining_op_count))
                }
                _ => None,
            };
            if let Some((cursor, remaining_op_count)) = runtime_safe_tail_entry {
                let Some(next_instruction_source) = execute_runtime_safe_active_block_tail_loop(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut available_cycles,
                    instruction_runtime_window,
                    step_collection,
                    cursor,
                    remaining_op_count,
                    prepared_effect_block_entry,
                )?
                else {
                    break;
                };
                if matches!(
                    next_instruction_source,
                    GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
                        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. }
                ) && batched_instruction_runtime_cycle_count == 0
                    && batched_prepared_static_runtime_cycle_count == 0
                    && batched_instruction_runtime_quiet_window.cycle_count() != 0
                {
                    prepared_static_runtime_quiet_window = batched_instruction_runtime_quiet_window;
                    #[cfg(test)]
                    {
                        machine.arm7tdmi_instruction_prepared_static_runtime_quiet_window_reuse_count = machine
                            .arm7tdmi_instruction_prepared_static_runtime_quiet_window_reuse_count
                            .saturating_add(1);
                    }
                }
                current_instruction_source = next_instruction_source;
                continue;
            }

            let mut carried_next_tail_cursor = None;
            let instruction_step = match current_instruction_source {
                GbaMachineArm7tdmiInstructionExecutionSource::Standard => {
                    machine.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint(cached_decoded_instruction_hint)?
                }
                GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source) => machine
                    .execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
                        standard_execution_source,
                        cached_decoded_instruction_hint,
                    )?,
                GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(cursor) => {
                    let Some(active_block_tail_step) = try_execute_next_active_block_tail_instruction(machine, cursor)? else {
                        // Runtime chunk flushing can surface interrupts or clear the active block cursor
                        // between tail discovery and the next tail execution attempt. Fall back to the
                        // outer instruction loop instead of treating that as a fatal invariant break.
                        instruction_runtime_window.flush_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            step_collection,
                        )?;
                        break;
                    };
                    let (instruction_step, next_tail_cursor) = active_block_tail_step.into_parts();
                    carried_next_tail_cursor = Some(next_tail_cursor);
                    instruction_step
                }
                GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(cursor) => {
                    let Some(active_block_tail_step) = try_execute_next_trusted_active_block_tail_instruction(machine, cursor)? else {
                        instruction_runtime_window.flush_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            step_collection,
                        )?;
                        break;
                    };
                    let (instruction_step, next_tail_cursor) = active_block_tail_step.into_parts();
                    carried_next_tail_cursor = Some(next_tail_cursor);
                    instruction_step
                }
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. } => {
                    machine.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint(cached_decoded_instruction_hint)?
                }
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. } => {
                    machine.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint(cached_decoded_instruction_hint)?
                }
                GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { cursor, .. } => {
                    let active_block_tail_step = if prebatchable_instruction {
                        execute_next_runtime_safe_active_block_tail_instruction(machine, cursor)?
                    } else {
                        try_execute_next_active_block_tail_instruction(machine, cursor)?
                    };
                    let Some(active_block_tail_step) = active_block_tail_step else {
                        instruction_runtime_window.flush_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            step_collection,
                        )?;
                        break;
                    };
                    let (instruction_step, next_tail_cursor) = active_block_tail_step.into_parts();
                    carried_next_tail_cursor = Some(next_tail_cursor);
                    instruction_step
                }
            };
            if instruction_step.cycle_count() == 0 {
                return Err(DolrusError::new("gba machine ARM7TDMI timing recorded a zero-cycle instruction"));
            }
            arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
                .executed_instruction_count
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during machine stepping"))?;
            let post_instruction_dma_service_summary = if dma_quiet_instruction_source || machine.dma_controller.pending_channel().is_none() {
                None
            } else {
                Some(machine.service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(collect_dma_service_diagnostics)?)
            };
            arm7tdmi_step_summary.serviced_dma_transfer_count = arm7tdmi_step_summary
                .serviced_dma_transfer_count
                .checked_add(post_instruction_dma_service_summary.map_or(0, GbaMachineDmaServiceSummary::serviced_transfer_count))
                .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed after instruction execution"))?;
            if collect_dma_service_diagnostics && let Some(post_instruction_dma_service_summary) = post_instruction_dma_service_summary {
                record_dma_service_summary_diagnostics(&mut arm7tdmi_step_summary, post_instruction_dma_service_summary);
            }
            let consumed_instruction_cycle_count = instruction_step.cycle_count().min(available_cycles);
            let should_recheck_irq_after_instruction_runtime = current_runtime_quiet_window
                .is_some_and(|quiet_window| quiet_window.stops_at_only_irq_entry_deadline() && quiet_window.cycle_count() <= consumed_instruction_cycle_count);
            consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, consumed_instruction_cycle_count)?;
            if prebatchable_instruction
                && instruction_step.cycle_count() <= available_cycles
                && instruction_runtime_window.can_batch_cycles(instruction_step.cycle_count())?
                && post_instruction_dma_service_summary.is_none_or(GbaMachineDmaServiceSummary::matches_idle_summary)
                && instruction_step.audio_mmio_replay_plan().is_none()
            {
                instruction_runtime_window
                    .record_batched_cycles(instruction_step.cycle_count(), "gba machine batched runtime instruction cycle count overflowed")?;
            } else {
                instruction_runtime_window.flush_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    step_collection,
                )?;
                instruction_runtime_window.service_instruction_boundaries(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &instruction_step,
                    cached_decoded_instruction.map(|decoded_instruction| decoded_instruction.handler_kind),
                    thumb_load_store_runtime_flush_diagnostic,
                    consumed_instruction_cycle_count,
                    post_instruction_dma_service_summary,
                    step_collection,
                    current_runtime_quiet_window.is_some(),
                )?;
                if should_recheck_irq_after_instruction_runtime {
                    synchronize_arm7tdmi_irq_entry_delay(machine)?;
                    if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
                        break;
                    }
                }
            }

            if instruction_completes_no_bios_irq_handler_return(&instruction_step) {
                machine.no_bios_irq_handler_active = false;
                if !machine.complete_pending_no_bios_intr_wait_after_irq_handler_return()? {
                    instruction_runtime_window.flush_with_proven_quiet_window(
                        machine,
                        machine_step_outcome,
                        &mut arm7tdmi_step_summary,
                        &mut runtime_boundary_accumulator,
                        step_collection,
                    )?;
                    break;
                }
            }

            if instruction_step.cycle_count() > available_cycles {
                machine.arm7tdmi_cycle_overrun = instruction_step.cycle_count() - available_cycles;
                available_cycles = 0;
                instruction_runtime_window.flush_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    step_collection,
                )?;
                break;
            }

            available_cycles -= instruction_step.cycle_count();
            if instruction_runtime_window.is_exactly_full() {
                instruction_runtime_window.flush_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    step_collection,
                )?;
                break;
            }

            if available_cycles == 0 {
                instruction_runtime_window.flush_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    step_collection,
                )?;
                break;
            }

            let prepared_instruction_source = if instruction_runtime_window.has_batched_cycles() {
                if prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(machine)?.is_some() {
                    instruction_runtime_window.flush_with_proven_quiet_window(
                        machine,
                        machine_step_outcome,
                        &mut arm7tdmi_step_summary,
                        &mut runtime_boundary_accumulator,
                        step_collection,
                    )?;
                    let carried_instruction_quiet_window = instruction_runtime_window.quiet_window();
                    if batched_prepared_static_runtime_cycle_count == 0 && carried_instruction_quiet_window.cycle_count() != 0 {
                        prepared_static_runtime_quiet_window = carried_instruction_quiet_window;
                        #[cfg(test)]
                        {
                            machine.arm7tdmi_instruction_prepared_static_runtime_quiet_window_reuse_count = machine
                                .arm7tdmi_instruction_prepared_static_runtime_quiet_window_reuse_count
                                .saturating_add(1);
                        }
                    }
                    prepared_static_instruction_execution_source_for_current_execution(machine)?
                } else {
                    None
                }
            } else {
                prepared_static_instruction_execution_source_for_current_execution(machine)?
            };
            if let Some(prepared_instruction_source) = prepared_instruction_source {
                current_instruction_source = prepared_instruction_source;
                continue;
            }

            if let Some(next_tail_cursor) = carried_next_tail_cursor {
                let Some(next_instruction_source) = next_active_block_tail_execution_source_from_carried_cursor(
                    machine,
                    next_tail_cursor,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut instruction_runtime_window,
                    step_collection,
                )?
                else {
                    break;
                };
                current_instruction_source = next_instruction_source;
                continue;
            }

            if let GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { remaining_op_count, .. } = current_instruction_source {
                if remaining_op_count > 1 {
                    let Some(next_cursor) = machine.active_arm7tdmi_block_tail_cursor_for_current_execution()? else {
                        instruction_runtime_window.flush_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            step_collection,
                        )?;
                        break;
                    };
                    current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail {
                        cursor: next_cursor,
                        remaining_op_count: remaining_op_count - 1,
                    };
                    continue;
                }
            }

            let Some(active_block_tail_cursor) = machine.active_arm7tdmi_block_tail_cursor_for_sequential_fallthrough(&instruction_step) else {
                instruction_runtime_window.flush_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    step_collection,
                )?;
                break;
            };
            current_instruction_source = active_block_tail_execution_source_from_cursor(active_block_tail_cursor);
        }
    }

    runtime_boundary_accumulator.finalize(&mut arm7tdmi_step_summary, machine_step_outcome)?;
    Ok(arm7tdmi_step_summary)
}

fn record_runtime_hardware_step_diagnostic_reasons(
    step_outcome: &mut GbaMachineStepOutcome,
    chunk: GbaMachineRuntimeHardwareStep,
) {
    if !chunk.ppu_runtime_step_outcome.is_eventless() {
        step_outcome.record_runtime_boundary_exact_cycle_reason(GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge);
    }
    if !chunk.audio_step_chunk.is_eventless() {
        step_outcome.record_runtime_boundary_exact_cycle_reason(GbaMachineRuntimeBoundaryDiagnosticReason::AudioSample);
    }
    if !chunk.timer_step_chunk.is_eventless() {
        step_outcome.record_runtime_boundary_exact_cycle_reason(GbaMachineRuntimeBoundaryDiagnosticReason::TimerOverflow);
    }
    if chunk.serial_step_outcome.advanced_transfer() || chunk.serial_step_outcome.transfer_ready_to_finish() {
        step_outcome.record_runtime_boundary_exact_cycle_reason(GbaMachineRuntimeBoundaryDiagnosticReason::SerialTransfer);
    }
}

fn record_dma_service_summary_diagnostics(
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    dma_service_summary: GbaMachineDmaServiceSummary,
) {
    if dma_service_summary.serviced_transfer_count() == 0 {
        return;
    }

    arm7tdmi_step_summary
        .dma_service_diagnostics
        .accumulate(dma_service_summary.diagnostics());
}

fn service_overrun_runtime_step_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    if active_cycle_count == 0 {
        return Ok(());
    }

    let Some(mut pending_audio_mmio_replay) = machine.arm7tdmi_audio_mmio_replay_overrun.take() else {
        if let Some(mut overrun_quiet_window) = overrun_runtime_quiet_window_without_audio_replay(machine, active_cycle_count)? {
            return service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                active_cycle_count,
                step_collection,
                Some(&mut overrun_quiet_window),
                None,
                Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::AudioMmioOverrun),
            );
        }
        return service_runtime_step_cycles(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
        );
    };
    machine.invalidate_runtime_audio_mmio_replay_deadline();

    continue_instruction_audio_mmio_timed_step(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        pending_audio_mmio_replay.replay_plan(),
        pending_audio_mmio_replay.elapsed_instruction_cycle_count(),
        active_cycle_count,
        step_collection,
    )?;
    if !pending_audio_mmio_replay.consume_cycles(active_cycle_count)? {
        machine.arm7tdmi_audio_mmio_replay_overrun = Some(pending_audio_mmio_replay);
        machine.invalidate_runtime_audio_mmio_replay_deadline();
    }

    Ok(())
}

fn overrun_runtime_quiet_window_without_audio_replay(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<Option<GbaMachineLocalQuietWindowProof>, DolrusError> {
    let Some(next_runtime_boundary) = next_non_low_power_scheduler_runtime_boundary(machine)? else {
        return Ok(Some(GbaMachineLocalQuietWindowProof::capped_by_request(active_cycle_count)));
    };

    if next_runtime_boundary.cycle_count > active_cycle_count {
        return Ok(Some(GbaMachineLocalQuietWindowProof::capped_by_request(active_cycle_count)));
    }
    if next_runtime_boundary
        .reasons
        .contains_eventful_runtime_boundary()
        || (next_runtime_boundary.cycle_count == active_cycle_count
            && next_runtime_boundary
                .reasons
                .contains_carriable_scheduler_only_runtime_boundary())
    {
        return Ok(Some(GbaMachineLocalQuietWindowProof::stopped_by_boundary(next_runtime_boundary)));
    }

    Ok(None)
}

#[cfg(test)]
mod tests;
