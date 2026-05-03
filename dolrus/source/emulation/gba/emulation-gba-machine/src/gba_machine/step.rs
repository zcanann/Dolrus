use common_errors::DolrusError;
use common_types::ZeroIsNoneU32;
use emulation_arm_arm7tdmi::{
    Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode, Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation,
    decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_audio::GbaAudioTimerStepChunk;
use emulation_gba_dma::GbaDmaTransferTiming;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};
use emulation_gba_ppu::GbaPpuStepOutcome;
use emulation_gba_serial::GbaSerialStepOutcome;
use emulation_gba_timers::{GBA_TIMER_COUNT, GbaTimerId, GbaTimerStepChunk};

use super::arm7tdmi_block_store::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiBlockMemoryPlanKind};
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_execution::{GbaMachineArm7tdmiActiveBlockTailInstructionStep, GbaMachineArm7tdmiStandardExecutionSource, performance_handler_kind};
use super::arm7tdmi_irq_delivery::{
    arm7tdmi_low_power_state_wake_condition_is_met, consume_arm7tdmi_irq_entry_delay_cycles, service_pending_arm7tdmi_interrupt_request,
    service_pending_arm7tdmi_interrupt_request_if_delay_elapsed, synchronize_arm7tdmi_irq_entry_delay,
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

impl GbaMachine {
    #[deprecated(note = "Prefer step_into(...) to reuse caller-owned outcome storage and avoid owned step allocation.")]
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
    RuntimeSafeActiveBlockTail {
        cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        remaining_op_count: u16,
    },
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

    fn accumulate_with_trailing_cycles(
        &mut self,
        other: Self,
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if self.first_hblank_post_edge_cycle_count.is_none() {
            if let Some(first_hblank_post_edge_cycle_count) = other.first_hblank_post_edge_cycle_count.get() {
                self.first_hblank_post_edge_cycle_count.set(
                    first_hblank_post_edge_cycle_count
                        .checked_add(trailing_active_cycle_count)
                        .ok_or_else(|| DolrusError::new("gba machine PPU HBlank post-edge cycle count accumulation overflowed"))?,
                );
            }
        }
        if self.first_vblank_post_edge_cycle_count.is_none() {
            if let Some(first_vblank_post_edge_cycle_count) = other.first_vblank_post_edge_cycle_count.get() {
                self.first_vblank_post_edge_cycle_count.set(
                    first_vblank_post_edge_cycle_count
                        .checked_add(trailing_active_cycle_count)
                        .ok_or_else(|| DolrusError::new("gba machine PPU VBlank post-edge cycle count accumulation overflowed"))?,
                );
            }
        }
        self.ppu_step_outcome.accumulate(other.ppu_step_outcome);

        Ok(())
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineRuntimeBoundaryReason {
    PpuPhaseEdge,
    AudioSample,
    TimerOverflow,
    SerialTransfer,
    IrqEntryDeadline,
    LowPowerWake,
    AudioMmioReplayWrite,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineRuntimeBoundaryReasonSet {
    bitmask: u8,
}

impl GbaMachineRuntimeBoundaryReasonSet {
    const PPU_PHASE_EDGE_BIT: u8 = 1 << 0;
    const AUDIO_SAMPLE_BIT: u8 = 1 << 1;
    const TIMER_OVERFLOW_BIT: u8 = 1 << 2;
    const SERIAL_TRANSFER_BIT: u8 = 1 << 3;
    const IRQ_ENTRY_DEADLINE_BIT: u8 = 1 << 4;
    const LOW_POWER_WAKE_BIT: u8 = 1 << 5;
    const AUDIO_MMIO_REPLAY_WRITE_BIT: u8 = 1 << 6;

    fn insert(
        &mut self,
        reason: GbaMachineRuntimeBoundaryReason,
    ) {
        self.bitmask |= match reason {
            GbaMachineRuntimeBoundaryReason::PpuPhaseEdge => Self::PPU_PHASE_EDGE_BIT,
            GbaMachineRuntimeBoundaryReason::AudioSample => Self::AUDIO_SAMPLE_BIT,
            GbaMachineRuntimeBoundaryReason::TimerOverflow => Self::TIMER_OVERFLOW_BIT,
            GbaMachineRuntimeBoundaryReason::SerialTransfer => Self::SERIAL_TRANSFER_BIT,
            GbaMachineRuntimeBoundaryReason::IrqEntryDeadline => Self::IRQ_ENTRY_DEADLINE_BIT,
            GbaMachineRuntimeBoundaryReason::LowPowerWake => Self::LOW_POWER_WAKE_BIT,
            GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite => Self::AUDIO_MMIO_REPLAY_WRITE_BIT,
        };
    }

    fn contains(
        self,
        reason: GbaMachineRuntimeBoundaryReason,
    ) -> bool {
        self.bitmask
            & match reason {
                GbaMachineRuntimeBoundaryReason::PpuPhaseEdge => Self::PPU_PHASE_EDGE_BIT,
                GbaMachineRuntimeBoundaryReason::AudioSample => Self::AUDIO_SAMPLE_BIT,
                GbaMachineRuntimeBoundaryReason::TimerOverflow => Self::TIMER_OVERFLOW_BIT,
                GbaMachineRuntimeBoundaryReason::SerialTransfer => Self::SERIAL_TRANSFER_BIT,
                GbaMachineRuntimeBoundaryReason::IrqEntryDeadline => Self::IRQ_ENTRY_DEADLINE_BIT,
                GbaMachineRuntimeBoundaryReason::LowPowerWake => Self::LOW_POWER_WAKE_BIT,
                GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite => Self::AUDIO_MMIO_REPLAY_WRITE_BIT,
            }
            != 0
    }

    const fn contains_eventful_runtime_boundary(self) -> bool {
        self.bitmask & (Self::PPU_PHASE_EDGE_BIT | Self::AUDIO_SAMPLE_BIT | Self::TIMER_OVERFLOW_BIT | Self::SERIAL_TRANSFER_BIT) != 0
    }

    const fn eventful_runtime_boundary_reasons(self) -> Self {
        Self {
            bitmask: self.bitmask & (Self::PPU_PHASE_EDGE_BIT | Self::AUDIO_SAMPLE_BIT | Self::TIMER_OVERFLOW_BIT | Self::SERIAL_TRANSFER_BIT),
        }
    }

    const fn contains_scheduler_only_runtime_boundary(self) -> bool {
        self.bitmask & (Self::IRQ_ENTRY_DEADLINE_BIT | Self::LOW_POWER_WAKE_BIT | Self::AUDIO_MMIO_REPLAY_WRITE_BIT) != 0
            && !self.contains_eventful_runtime_boundary()
    }

    const fn contains_carriable_scheduler_only_runtime_boundary(self) -> bool {
        self.bitmask & (Self::IRQ_ENTRY_DEADLINE_BIT | Self::AUDIO_MMIO_REPLAY_WRITE_BIT) != 0
            && self.bitmask & !(Self::IRQ_ENTRY_DEADLINE_BIT | Self::AUDIO_MMIO_REPLAY_WRITE_BIT) == 0
    }
}

impl GbaMachineRuntimeBoundaryReason {
    const fn diagnostic_reason(self) -> GbaMachineRuntimeBoundaryDiagnosticReason {
        match self {
            Self::PpuPhaseEdge => GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge,
            Self::AudioSample => GbaMachineRuntimeBoundaryDiagnosticReason::AudioSample,
            Self::TimerOverflow => GbaMachineRuntimeBoundaryDiagnosticReason::TimerOverflow,
            Self::SerialTransfer => GbaMachineRuntimeBoundaryDiagnosticReason::SerialTransfer,
            Self::IrqEntryDeadline => GbaMachineRuntimeBoundaryDiagnosticReason::IrqEntryDeadline,
            Self::LowPowerWake => GbaMachineRuntimeBoundaryDiagnosticReason::LowPowerWake,
            Self::AudioMmioReplayWrite => GbaMachineRuntimeBoundaryDiagnosticReason::AudioMmioReplayWrite,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineRuntimeBoundary {
    cycle_count: u32,
    reasons: GbaMachineRuntimeBoundaryReasonSet,
}

impl GbaMachineRuntimeBoundary {
    fn new(
        cycle_count: u32,
        reason: GbaMachineRuntimeBoundaryReason,
    ) -> Self {
        let mut reasons = GbaMachineRuntimeBoundaryReasonSet::default();
        reasons.insert(reason);
        Self { cycle_count, reasons }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineLocalQuietWindowProof {
    cycle_count: u32,
    stopping_reasons: Option<GbaMachineRuntimeBoundaryReasonSet>,
}

impl GbaMachineLocalQuietWindowProof {
    const fn capped_by_request(cycle_count: u32) -> Self {
        Self {
            cycle_count,
            stopping_reasons: None,
        }
    }

    const fn stopped_by_boundary(boundary: GbaMachineRuntimeBoundary) -> Self {
        Self {
            cycle_count: boundary.cycle_count,
            stopping_reasons: Some(boundary.reasons),
        }
    }

    const fn cycle_count(self) -> u32 {
        self.cycle_count
    }

    const fn reaches_request_cap(
        self,
        requested_cycle_count: u32,
    ) -> bool {
        self.cycle_count == requested_cycle_count && self.stopping_reasons.is_none()
    }

    const fn eventless_prefix_before_eventful_boundary(self) -> Option<u32> {
        let Some(stopping_reasons) = self.stopping_reasons else {
            return None;
        };
        if stopping_reasons.contains_eventful_runtime_boundary() {
            return Some(self.cycle_count.saturating_sub(1));
        }

        None
    }

    const fn proves_eventless_runtime_advance(
        self,
        active_cycle_count: u32,
    ) -> bool {
        if active_cycle_count == 0 {
            return true;
        }

        match self.stopping_reasons {
            Some(stopping_reasons) => {
                self.cycle_count > active_cycle_count
                    || (self.cycle_count == active_cycle_count && stopping_reasons.contains_carriable_scheduler_only_runtime_boundary())
            }
            None => self.cycle_count >= active_cycle_count,
        }
    }

    const fn eventful_stopping_reasons_at_exact_boundary(
        self,
        active_cycle_count: u32,
    ) -> Option<GbaMachineRuntimeBoundaryReasonSet> {
        let Some(stopping_reasons) = self.stopping_reasons else {
            return None;
        };
        if active_cycle_count != 0 && self.cycle_count == active_cycle_count && stopping_reasons.contains_eventful_runtime_boundary() {
            return Some(stopping_reasons.eventful_runtime_boundary_reasons());
        }

        None
    }

    const fn eventful_stopping_reasons_within_runtime_advance(
        self,
        active_cycle_count: u32,
    ) -> Option<GbaMachineRuntimeBoundaryReasonSet> {
        let Some(stopping_reasons) = self.stopping_reasons else {
            return None;
        };
        if self.cycle_count != 0 && self.cycle_count < active_cycle_count && stopping_reasons.contains_eventful_runtime_boundary() {
            return Some(stopping_reasons.eventful_runtime_boundary_reasons());
        }

        None
    }

    const fn consume_runtime_advance(
        &mut self,
        active_cycle_count: u32,
    ) {
        self.cycle_count = self.cycle_count.saturating_sub(active_cycle_count);
    }

    #[cfg(test)]
    const fn stopping_reasons(self) -> Option<GbaMachineRuntimeBoundaryReasonSet> {
        self.stopping_reasons
    }
}

fn runtime_boundary_candidate(
    cycle_count: Option<u32>,
    reason: GbaMachineRuntimeBoundaryReason,
) -> Option<GbaMachineRuntimeBoundary> {
    cycle_count.map(|cycle_count| GbaMachineRuntimeBoundary::new(cycle_count, reason))
}

fn ppu_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu)
}

fn audio_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Audio)
}

fn timer_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Timer)
}

fn serial_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Serial)
}

fn irq_entry_delay_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::IrqDelay)
}

fn low_power_wake_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    if machine.arm7tdmi_low_power_state.is_some() && arm7tdmi_low_power_state_wake_condition_is_met(machine)? {
        return Ok(Some(0));
    }

    Ok(None)
}

fn audio_mmio_replay_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::AudioMmioReplay)
}

fn record_runtime_boundary_candidate(
    next_boundary: &mut Option<GbaMachineRuntimeBoundary>,
    candidate: Option<GbaMachineRuntimeBoundary>,
) {
    let Some(candidate) = candidate else {
        return;
    };

    match next_boundary {
        Some(next_boundary) if candidate.cycle_count > next_boundary.cycle_count => {}
        Some(next_boundary) if candidate.cycle_count == next_boundary.cycle_count => {
            next_boundary.reasons.bitmask |= candidate.reasons.bitmask;
        }
        _ => *next_boundary = Some(candidate),
    }
}

fn record_runtime_boundary_source_candidate(
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
    cycle_count: Option<u32>,
    reason: GbaMachineRuntimeBoundaryReason,
    source: GbaMachineRuntimeDeadlineSource,
) {
    let Some(candidate_cycle_count) = cycle_count else {
        return;
    };

    match next_boundary {
        Some((next_boundary, _)) if candidate_cycle_count > next_boundary.cycle_count => {}
        Some((next_boundary, source_bitmask)) if candidate_cycle_count == next_boundary.cycle_count => {
            next_boundary.reasons.insert(reason);
            *source_bitmask |= source.bitmask();
        }
        _ => {
            *next_boundary = Some((GbaMachineRuntimeBoundary::new(candidate_cycle_count, reason), source.bitmask()));
        }
    }
}

fn record_runtime_boundary_source_bitmask_candidate(
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
    cycle_count: u32,
    source_bitmask: u8,
) {
    if source_bitmask == 0 {
        return;
    }

    let candidate = runtime_boundary_from_cached_sources(cycle_count, source_bitmask);
    match next_boundary {
        Some((next_boundary, _)) if candidate.cycle_count > next_boundary.cycle_count => {}
        Some((next_boundary, cached_source_bitmask)) if candidate.cycle_count == next_boundary.cycle_count => {
            next_boundary.reasons.bitmask |= candidate.reasons.bitmask;
            *cached_source_bitmask |= source_bitmask;
        }
        _ => *next_boundary = Some((candidate, source_bitmask)),
    }
}

fn record_live_runtime_boundary_source_candidate(
    machine: &mut GbaMachine,
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
    cycle_count: Option<u32>,
    reason: GbaMachineRuntimeBoundaryReason,
    source: GbaMachineRuntimeDeadlineSource,
) {
    let Some(candidate_cycle_count) = cycle_count else {
        return;
    };
    let reconciles_boundary = match next_boundary {
        Some((next_boundary, _)) if candidate_cycle_count > next_boundary.cycle_count => false,
        Some((next_boundary, source_bitmask)) if candidate_cycle_count == next_boundary.cycle_count => *source_bitmask & source.bitmask() == 0,
        _ => true,
    };

    record_runtime_boundary_source_candidate(next_boundary, Some(candidate_cycle_count), reason, source);
    if reconciles_boundary {
        if let Some(reconcile_source) = runtime_boundary_live_reconcile_source(source) {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_boundary_live_reconcile(reconcile_source);
        }
    }
}

const fn runtime_boundary_live_reconcile_source(source: GbaMachineRuntimeDeadlineSource) -> Option<GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource> {
    match source {
        GbaMachineRuntimeDeadlineSource::Ppu => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Ppu),
        GbaMachineRuntimeDeadlineSource::Audio => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Audio),
        GbaMachineRuntimeDeadlineSource::Timer => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Timer),
        GbaMachineRuntimeDeadlineSource::Serial => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Serial),
        GbaMachineRuntimeDeadlineSource::IrqDelay | GbaMachineRuntimeDeadlineSource::AudioMmioReplay => None,
    }
}

fn record_live_eventful_runtime_boundary_source_candidates(
    machine: &mut GbaMachine,
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
) {
    let ppu_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        Some(ppu_cycle_count),
        GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
        GbaMachineRuntimeDeadlineSource::Ppu,
    );
    let audio_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        Some(audio_cycle_count),
        GbaMachineRuntimeBoundaryReason::AudioSample,
        GbaMachineRuntimeDeadlineSource::Audio,
    );
    let timer_cycle_count = machine.timer_controller.cycles_until_next_eventless_boundary();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        timer_cycle_count,
        GbaMachineRuntimeBoundaryReason::TimerOverflow,
        GbaMachineRuntimeDeadlineSource::Timer,
    );
    let serial_cycle_count = machine
        .serial_controller
        .cycles_until_next_eventless_boundary_from_local_state();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        serial_cycle_count,
        GbaMachineRuntimeBoundaryReason::SerialTransfer,
        GbaMachineRuntimeDeadlineSource::Serial,
    );
}

fn live_due_eventful_runtime_deadline_sources(machine: &GbaMachine) -> u8 {
    let mut due_source_bitmask = 0;
    if machine.ppu_controller.cycles_until_next_phase_edge() == 0 {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if machine.audio_controller.cycles_until_next_eventless_boundary() == 0 {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if machine.timer_controller.cycles_until_next_eventless_boundary() == Some(0) {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
    }
    if machine
        .serial_controller
        .cycles_until_next_eventless_boundary_from_local_state()
        == Some(0)
    {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    due_source_bitmask
}

fn live_eventless_runtime_advance_is_safe(
    machine: &GbaMachine,
    active_cycle_count: u32,
) -> bool {
    live_eventless_runtime_advance_cycle_count(machine, active_cycle_count) == Some(active_cycle_count)
}

fn live_eventless_runtime_advance_cycle_count(
    machine: &GbaMachine,
    requested_cycle_count: u32,
) -> Option<u32> {
    if requested_cycle_count == 0 {
        return Some(0);
    }

    let mut live_boundary_cycle_count = machine
        .ppu_controller
        .cycles_until_next_phase_edge()
        .min(machine.audio_controller.cycles_until_next_eventless_boundary());
    if let Some(timer_cycle_count) = machine.timer_controller.cycles_until_next_eventless_boundary() {
        live_boundary_cycle_count = live_boundary_cycle_count.min(timer_cycle_count);
    }
    if let Some(serial_cycle_count) = machine
        .serial_controller
        .cycles_until_next_eventless_boundary_from_local_state()
    {
        live_boundary_cycle_count = live_boundary_cycle_count.min(serial_cycle_count);
    }

    if live_boundary_cycle_count <= 1 {
        return None;
    }

    Some(requested_cycle_count.min(live_boundary_cycle_count - 1))
}

fn cached_runtime_boundary_and_sources(cached_boundary: Option<(u32, u8)>) -> Option<(GbaMachineRuntimeBoundary, u8)> {
    cached_boundary.map(|(cycle_count, source_bitmask)| (runtime_boundary_from_cached_sources(cycle_count, source_bitmask), source_bitmask))
}

fn runtime_boundary_from_cached_sources(
    cycle_count: u32,
    source_bitmask: u8,
) -> GbaMachineRuntimeBoundary {
    let mut reasons = GbaMachineRuntimeBoundaryReasonSet::default();
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Ppu.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Audio.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::AudioSample);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Timer.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::TimerOverflow);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Serial.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::SerialTransfer);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::IrqDelay.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::IrqEntryDeadline);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::AudioMmioReplay.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite);
    }

    GbaMachineRuntimeBoundary { cycle_count, reasons }
}

fn eventful_runtime_boundary_and_sources(machine: &mut GbaMachine) -> Result<Option<(GbaMachineRuntimeBoundary, u8)>, DolrusError> {
    if let Some(cached_boundary) = machine.cached_eventful_runtime_boundary() {
        let mut next_boundary_and_sources = cached_runtime_boundary_and_sources(cached_boundary);
        record_live_eventful_runtime_boundary_source_candidates(machine, &mut next_boundary_and_sources);
        machine.set_cached_eventful_runtime_boundary(
            next_boundary_and_sources
                .as_ref()
                .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
        );
        return Ok(next_boundary_and_sources);
    }

    let mut next_boundary_and_sources = None;
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        ppu_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
        GbaMachineRuntimeDeadlineSource::Ppu,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        audio_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::AudioSample,
        GbaMachineRuntimeDeadlineSource::Audio,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        timer_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::TimerOverflow,
        GbaMachineRuntimeDeadlineSource::Timer,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        serial_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::SerialTransfer,
        GbaMachineRuntimeDeadlineSource::Serial,
    );

    machine.set_cached_eventful_runtime_boundary(
        next_boundary_and_sources
            .as_ref()
            .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
    );
    Ok(next_boundary_and_sources)
}

fn next_eventless_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<GbaMachineRuntimeBoundary>, DolrusError> {
    Ok(eventful_runtime_boundary_and_sources(machine)?.map(|(boundary, _)| boundary))
}

fn cached_or_refreshed_eventful_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<(u32, u8)>, DolrusError> {
    Ok(eventful_runtime_boundary_and_sources(machine)?.map(|(boundary, source_bitmask)| (boundary.cycle_count, source_bitmask)))
}

fn next_non_low_power_scheduler_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<GbaMachineRuntimeBoundary>, DolrusError> {
    if let Some(cached_boundary) = machine.cached_non_low_power_scheduler_runtime_boundary() {
        let mut next_boundary_and_sources = cached_runtime_boundary_and_sources(cached_boundary);
        record_live_eventful_runtime_boundary_source_candidates(machine, &mut next_boundary_and_sources);
        machine.set_cached_non_low_power_scheduler_runtime_boundary(
            next_boundary_and_sources
                .as_ref()
                .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
        );
        return Ok(next_boundary_and_sources.map(|(boundary, _)| boundary));
    }

    let mut next_boundary_and_sources = None;
    if let Some((cycle_count, source_bitmask)) = cached_or_refreshed_eventful_runtime_boundary(machine)? {
        record_runtime_boundary_source_bitmask_candidate(&mut next_boundary_and_sources, cycle_count, source_bitmask);
    }
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        irq_entry_delay_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
        GbaMachineRuntimeDeadlineSource::IrqDelay,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        audio_mmio_replay_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite,
        GbaMachineRuntimeDeadlineSource::AudioMmioReplay,
    );

    machine.set_cached_non_low_power_scheduler_runtime_boundary(
        next_boundary_and_sources
            .as_ref()
            .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
    );

    Ok(next_boundary_and_sources.map(|(boundary, _)| boundary))
}

#[cfg(test)]
fn next_scheduler_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<GbaMachineRuntimeBoundary>, DolrusError> {
    let mut next_boundary = next_non_low_power_scheduler_runtime_boundary(machine)?;
    record_runtime_boundary_candidate(
        &mut next_boundary,
        runtime_boundary_candidate(
            low_power_wake_cycles_until_next_runtime_boundary(machine)?,
            GbaMachineRuntimeBoundaryReason::LowPowerWake,
        ),
    );

    Ok(next_boundary)
}

fn machine_local_runtime_quiet_window(
    machine: &mut GbaMachine,
    max_cycle_count: u32,
) -> Result<GbaMachineLocalQuietWindowProof, DolrusError> {
    machine
        .arm7tdmi_performance_counters
        .record_runtime_quiet_window_query();
    if max_cycle_count == 0 {
        return Ok(GbaMachineLocalQuietWindowProof::capped_by_request(0));
    }

    let mut next_boundary = next_non_low_power_scheduler_runtime_boundary(machine)?;
    record_runtime_boundary_candidate(
        &mut next_boundary,
        runtime_boundary_candidate(
            low_power_wake_cycles_until_next_runtime_boundary(machine)?,
            GbaMachineRuntimeBoundaryReason::LowPowerWake,
        ),
    );

    let Some(next_boundary) = next_boundary else {
        return Ok(GbaMachineLocalQuietWindowProof::capped_by_request(max_cycle_count));
    };
    if next_boundary.cycle_count <= max_cycle_count {
        if next_boundary.reasons.contains_scheduler_only_runtime_boundary() {
            machine
                .arm7tdmi_performance_counters
                .record_scheduler_only_runtime_boundary();
        }
        return Ok(GbaMachineLocalQuietWindowProof::stopped_by_boundary(next_boundary));
    }

    Ok(GbaMachineLocalQuietWindowProof::capped_by_request(max_cycle_count))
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
        loop {
            let cached_decoded_instruction = match current_instruction_source {
                GbaMachineArm7tdmiInstructionExecutionSource::Standard => machine.peek_cached_arm7tdmi_decoded_instruction_for_current_execution()?,
                GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source) => {
                    machine.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?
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
            let current_runtime_quiet_window = batchable_instruction_runtime_quiet_window(
                machine,
                available_cycles,
                batched_instruction_runtime_cycle_count,
                &mut batched_instruction_runtime_quiet_window,
                runtime_quiet_window_candidate,
            )?;
            let dma_quiet_instruction_source = instruction_source_is_dma_quiet(current_instruction_source, cached_decoded_instruction);
            let no_proof_thumb_load_store_diagnostic =
                if collect_public_step_diagnostics && (current_runtime_quiet_window.is_none() || !dma_quiet_instruction_source) {
                    no_proof_thumb_load_store_runtime_flush_diagnostic(machine, cached_decoded_instruction)?
                } else {
                    None
                };
            let batched_instruction_runtime_deadline_cycle_count = current_runtime_quiet_window.map_or(0, GbaMachineLocalQuietWindowProof::cycle_count);
            let prebatchable_instruction =
                runtime_prebatchable_candidate && current_runtime_quiet_window.is_some_and(instruction_runtime_quiet_window_allows_prebatching);
            if !prebatchable_instruction {
                if batched_instruction_runtime_cycle_count != 0 {
                    cached_decoded_instruction_hint = None;
                    current_instruction_source = match current_instruction_source {
                        GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_) => GbaMachineArm7tdmiInstructionExecutionSource::Standard,
                        GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(cursor) => {
                            GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(cursor)
                        }
                        instruction_source => instruction_source,
                    };
                }
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut batched_instruction_runtime_quiet_window,
                )?;
            }

            if let GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { cursor, remaining_op_count } = current_instruction_source
                && current_runtime_quiet_window.is_some()
                && prebatchable_instruction
                && remaining_op_count != 0
            {
                let Some(next_instruction_source) = execute_runtime_safe_active_block_tail_loop(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut available_cycles,
                    &mut batched_instruction_runtime_cycle_count,
                    batched_instruction_runtime_deadline_cycle_count,
                    &mut batched_instruction_runtime_quiet_window,
                    step_collection,
                    cursor,
                    remaining_op_count,
                )?
                else {
                    break;
                };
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
                        flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            &mut batched_instruction_runtime_cycle_count,
                            step_collection,
                            &mut batched_instruction_runtime_quiet_window,
                        )?;
                        break;
                    };
                    let (instruction_step, next_tail_cursor) = active_block_tail_step.into_parts();
                    carried_next_tail_cursor = Some(next_tail_cursor);
                    instruction_step
                }
                GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(cursor) => {
                    let Some(active_block_tail_step) = try_execute_next_trusted_active_block_tail_instruction(machine, cursor)? else {
                        flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            &mut batched_instruction_runtime_cycle_count,
                            step_collection,
                            &mut batched_instruction_runtime_quiet_window,
                        )?;
                        break;
                    };
                    let (instruction_step, next_tail_cursor) = active_block_tail_step.into_parts();
                    carried_next_tail_cursor = Some(next_tail_cursor);
                    instruction_step
                }
                GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { cursor, .. } => {
                    let active_block_tail_step = if prebatchable_instruction {
                        execute_next_runtime_safe_active_block_tail_instruction(machine, cursor)?
                    } else {
                        try_execute_next_active_block_tail_instruction(machine, cursor)?
                    };
                    let Some(active_block_tail_step) = active_block_tail_step else {
                        flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            &mut batched_instruction_runtime_cycle_count,
                            step_collection,
                            &mut batched_instruction_runtime_quiet_window,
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
            consume_machine_active_cycles(machine, &mut arm7tdmi_step_summary, consumed_instruction_cycle_count)?;
            if prebatchable_instruction
                && instruction_step.cycle_count() <= available_cycles
                && instruction_runtime_batch_fits_within_deadline(
                    batched_instruction_runtime_cycle_count,
                    instruction_step.cycle_count(),
                    batched_instruction_runtime_deadline_cycle_count,
                )?
                && post_instruction_dma_service_summary.is_none_or(GbaMachineDmaServiceSummary::matches_idle_summary)
                && instruction_step.audio_mmio_replay_plan().is_none()
            {
                batched_instruction_runtime_cycle_count = batched_instruction_runtime_cycle_count
                    .checked_add(instruction_step.cycle_count())
                    .ok_or_else(|| DolrusError::new("gba machine batched runtime instruction cycle count overflowed"))?;
            } else {
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut batched_instruction_runtime_quiet_window,
                )?;
                service_instruction_runtime_boundaries(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &instruction_step,
                    cached_decoded_instruction.map(|decoded_instruction| decoded_instruction.handler_kind),
                    no_proof_thumb_load_store_diagnostic,
                    consumed_instruction_cycle_count,
                    post_instruction_dma_service_summary,
                    step_collection,
                    current_runtime_quiet_window
                        .is_some()
                        .then_some(&mut batched_instruction_runtime_quiet_window),
                )?;
            }

            if instruction_completes_no_bios_irq_handler_return(&instruction_step) {
                machine.no_bios_irq_handler_active = false;
                if !machine.complete_pending_no_bios_intr_wait_after_irq_handler_return()? {
                    flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                        machine,
                        machine_step_outcome,
                        &mut arm7tdmi_step_summary,
                        &mut runtime_boundary_accumulator,
                        &mut batched_instruction_runtime_cycle_count,
                        step_collection,
                        &mut batched_instruction_runtime_quiet_window,
                    )?;
                    break;
                }
            }

            if instruction_step.cycle_count() > available_cycles {
                machine.arm7tdmi_cycle_overrun = instruction_step.cycle_count() - available_cycles;
                available_cycles = 0;
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut batched_instruction_runtime_quiet_window,
                )?;
                break;
            }

            available_cycles -= instruction_step.cycle_count();
            if batched_instruction_runtime_cycle_count != 0 && batched_instruction_runtime_cycle_count == batched_instruction_runtime_deadline_cycle_count {
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut batched_instruction_runtime_quiet_window,
                )?;
                break;
            }

            if available_cycles == 0 {
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut batched_instruction_runtime_quiet_window,
                )?;
                break;
            }

            if let Some(next_tail_cursor) = carried_next_tail_cursor {
                let Some(next_instruction_source) = next_active_block_tail_execution_source_from_carried_cursor(
                    machine,
                    next_tail_cursor,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut batched_instruction_runtime_cycle_count,
                    step_collection,
                    Some(&mut batched_instruction_runtime_quiet_window),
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
                        flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                            machine,
                            machine_step_outcome,
                            &mut arm7tdmi_step_summary,
                            &mut runtime_boundary_accumulator,
                            &mut batched_instruction_runtime_cycle_count,
                            step_collection,
                            &mut batched_instruction_runtime_quiet_window,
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
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    &mut arm7tdmi_step_summary,
                    &mut runtime_boundary_accumulator,
                    &mut batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut batched_instruction_runtime_quiet_window,
                )?;
                break;
            };
            current_instruction_source = active_block_tail_execution_source_from_cursor(active_block_tail_cursor);
        }
    }

    runtime_boundary_accumulator.finalize(&mut arm7tdmi_step_summary, machine_step_outcome)?;
    Ok(arm7tdmi_step_summary)
}

fn arm7tdmi_instruction_execution_source_for_current_execution(machine: &mut GbaMachine) -> Result<GbaMachineArm7tdmiInstructionExecutionSource, DolrusError> {
    let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    let Some(active_block_tail_cursor) = machine.active_arm7tdmi_block_tail_cursor_for_standard_execution_source(standard_execution_source) else {
        return Ok(GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source));
    };

    Ok(active_block_tail_execution_source_from_cursor(active_block_tail_cursor))
}

fn active_block_tail_execution_source_from_cursor(
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor
) -> GbaMachineArm7tdmiInstructionExecutionSource {
    let runtime_safe_tail_op_count = active_block_tail_cursor.remaining_runtime_safe_op_count();
    if runtime_safe_tail_op_count != 0 {
        return GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail {
            cursor: active_block_tail_cursor,
            remaining_op_count: runtime_safe_tail_op_count,
        };
    }

    GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(active_block_tail_cursor)
}

fn instruction_source_is_runtime_prebatchable(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. } => true,
        GbaMachineArm7tdmiInstructionExecutionSource::Standard
        | GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_) => instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction),
    }
}

fn instruction_source_can_carry_runtime_quiet_window(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. } => true,
        GbaMachineArm7tdmiInstructionExecutionSource::Standard
        | GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_) => {
            instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction)
                || instruction_is_branch_runtime_proof_candidate(cached_decoded_instruction)
                || instruction_is_thumb_register_control_transfer_runtime_proof_candidate(cached_decoded_instruction)
                || instruction_is_read_only_memory_runtime_proof_candidate(cached_decoded_instruction)
        }
    }
}

fn instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<bool, DolrusError> {
    if matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
    ) {
        return Ok(false);
    }
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return Ok(false);
    };
    if decoded_instruction.flags.writes_program_counter_candidate()
        || decoded_instruction.flags.control_transfer_candidate()
        || decoded_instruction.flags.hle_software_interrupt_candidate()
        || decoded_instruction.flags.slow_path_required()
    {
        return Ok(false);
    }

    if decoded_instruction.handler_kind == DecodedHandlerKind::ThumbBlockDataTransfer {
        return instruction_source_can_carry_runtime_quiet_window_with_direct_safe_thumb_block_store(machine, decoded_instruction);
    }
    if decoded_instruction.handler_kind != DecodedHandlerKind::ThumbLoadStore {
        return Ok(false);
    }

    let Some((store_address, access_width)) = direct_safe_thumb_load_store_runtime_store_access(machine, decoded_instruction.raw_opcode_bits as u16)? else {
        return Ok(false);
    };
    if store_address != access_width.aligned_address(store_address) {
        return Ok(false);
    }

    Ok(machine
        .prove_direct_safe_store_region(store_address, access_width)?
        .is_some())
}

fn instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<bool, DolrusError> {
    if matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
    ) {
        return Ok(false);
    }
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return Ok(false);
    };
    if decoded_instruction.handler_kind != DecodedHandlerKind::ThumbLoadStore {
        return Ok(false);
    }

    let Some((store_address, access_width)) = direct_safe_thumb_load_store_runtime_store_access(machine, decoded_instruction.raw_opcode_bits as u16)? else {
        return Ok(false);
    };
    if access_width != Arm7tdmiMemoryAccessWidth::Halfword {
        return Ok(false);
    }
    if store_address != access_width.aligned_address(store_address) {
        return Ok(false);
    }
    if store_address == GBA_IO_REGISTER_WAITCNT_ADDRESS {
        return Ok(true);
    }

    let Some(stored_value) = thumb_load_store_runtime_stored_value(machine, decoded_instruction.raw_opcode_bits as u16)? else {
        return Ok(false);
    };
    interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(machine, store_address, stored_value as u16)
}

fn interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(
    machine: &GbaMachine,
    store_address: u32,
    stored_value: u16,
) -> Result<bool, DolrusError> {
    let register_bank = machine.memory_map.io_register_bank()?;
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

fn direct_safe_thumb_load_store_runtime_store_access(
    machine: &GbaMachine,
    raw_opcode_bits: u16,
) -> Result<Option<(u32, Arm7tdmiMemoryAccessWidth)>, DolrusError> {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            immediate_offset,
            operation,
            ..
        }) => {
            let Some(access_width) = thumb_store_access_width(operation) else {
                return Ok(None);
            };
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            Ok(Some((base_address.wrapping_add(immediate_offset), access_width)))
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            operation,
            ..
        }) => {
            let Some(access_width) = thumb_store_access_width(operation) else {
                return Ok(None);
            };
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            let offset_value = machine
                .arm7tdmi_register_file
                .read_register(offset_register_index)?;
            Ok(Some((base_address.wrapping_add(offset_value), access_width)))
        }
        _ => Ok(None),
    }
}

fn thumb_load_store_runtime_stored_value(
    machine: &GbaMachine,
    raw_opcode_bits: u16,
) -> Result<Option<u32>, DolrusError> {
    let data_register_index = match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            data_register_index,
            operation,
            ..
        })
        | Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            data_register_index,
            operation,
            ..
        }) if thumb_store_access_width(operation).is_some() => data_register_index,
        _ => return Ok(None),
    };

    machine
        .arm7tdmi_register_file
        .read_register(data_register_index)
        .map(Some)
}

const fn thumb_store_access_width(operation: Arm7tdmiThumbLoadStoreOperation) -> Option<Arm7tdmiMemoryAccessWidth> {
    match operation {
        Arm7tdmiThumbLoadStoreOperation::StoreWord => Some(Arm7tdmiMemoryAccessWidth::Word),
        Arm7tdmiThumbLoadStoreOperation::StoreByte => Some(Arm7tdmiMemoryAccessWidth::Byte),
        Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Some(Arm7tdmiMemoryAccessWidth::Halfword),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct GbaMachineArm7tdmiNoProofThumbLoadStoreDiagnostic {
    raw_opcode_bits: u16,
    address: Option<u32>,
    access_width: Option<Arm7tdmiMemoryAccessWidth>,
    stored_value: Option<u32>,
    dma_pending: bool,
}

fn no_proof_thumb_load_store_runtime_flush_diagnostic(
    machine: &GbaMachine,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<Option<GbaMachineArm7tdmiNoProofThumbLoadStoreDiagnostic>, DolrusError> {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return Ok(None);
    };
    if decoded_instruction.handler_kind != DecodedHandlerKind::ThumbLoadStore {
        return Ok(None);
    }

    let raw_opcode_bits = decoded_instruction.raw_opcode_bits as u16;
    Ok(Some(GbaMachineArm7tdmiNoProofThumbLoadStoreDiagnostic {
        raw_opcode_bits,
        address: thumb_load_store_runtime_access_address(machine, raw_opcode_bits)?,
        access_width: thumb_load_store_runtime_access_width(raw_opcode_bits),
        stored_value: thumb_load_store_runtime_stored_value(machine, raw_opcode_bits)?,
        dma_pending: machine.dma_controller.pending_channel().is_some(),
    }))
}

fn thumb_load_store_runtime_access_width(raw_opcode_bits: u16) -> Option<Arm7tdmiMemoryAccessWidth> {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. }) => Some(Arm7tdmiMemoryAccessWidth::Word),
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) | Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. }) => {
            match operation {
                Arm7tdmiThumbLoadStoreOperation::LoadWord | Arm7tdmiThumbLoadStoreOperation::StoreWord => Some(Arm7tdmiMemoryAccessWidth::Word),
                Arm7tdmiThumbLoadStoreOperation::LoadByte | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte | Arm7tdmiThumbLoadStoreOperation::StoreByte => {
                    Some(Arm7tdmiMemoryAccessWidth::Byte)
                }
                Arm7tdmiThumbLoadStoreOperation::LoadHalfword
                | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
                | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Some(Arm7tdmiMemoryAccessWidth::Halfword),
            }
        }
        None => None,
    }
}

fn thumb_load_store_runtime_access_address(
    machine: &GbaMachine,
    raw_opcode_bits: u16,
) -> Result<Option<u32>, DolrusError> {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { immediate_offset, .. }) => {
            let program_counter_value = machine
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            Ok(Some((program_counter_value & 0xFFFF_FFFC).wrapping_add(immediate_offset)))
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            immediate_offset,
            ..
        }) => {
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            Ok(Some(base_address.wrapping_add(immediate_offset)))
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            ..
        }) => {
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            let offset_value = machine
                .arm7tdmi_register_file
                .read_register(offset_register_index)?;
            Ok(Some(base_address.wrapping_add(offset_value)))
        }
        None => Ok(None),
    }
}

fn instruction_source_can_carry_runtime_quiet_window_with_direct_safe_thumb_block_store(
    machine: &GbaMachine,
    decoded_instruction: CachedDecodedInstruction,
) -> Result<bool, DolrusError> {
    let Some(decoded_block_data_transfer_opcode) = decoded_instruction
        .thumb_block_data_transfer_opcode
        .decoded_opcode()
    else {
        return Ok(false);
    };

    let Some(start_address) = direct_safe_thumb_block_store_runtime_start_address(machine, decoded_block_data_transfer_opcode.opcode())? else {
        return Ok(false);
    };
    let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
    for transfer_number in 0..register_walk_plan.register_count() {
        let Some(transfer_address) = checked_thumb_block_store_runtime_word_address(start_address, transfer_number) else {
            return Ok(false);
        };
        if machine
            .prove_direct_safe_store_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)?
            .is_none()
        {
            return Ok(false);
        }
    }

    Ok(true)
}

fn direct_safe_thumb_block_store_runtime_start_address(
    machine: &GbaMachine,
    opcode: Arm7tdmiThumbBlockDataTransferOpcode,
) -> Result<Option<u32>, DolrusError> {
    match opcode {
        Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list,
            increment_address: false,
            pre_index: true,
        } => {
            if register_list == 0 {
                return Ok(None);
            }
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
            if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
                return Ok(None);
            }
            Ok(Some(base_address.wrapping_sub(
                u32::from(register_list.count_ones()) * Arm7tdmiMemoryAccessWidth::Word.byte_count(),
            )))
        }
        Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address: true,
            pre_index: false,
        } => {
            if register_list == 0 {
                return Ok(None);
            }
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
                return Ok(None);
            }
            Ok(Some(base_address))
        }
        _ => Ok(None),
    }
}

fn checked_thumb_block_store_runtime_word_address(
    start_address: u32,
    transfer_number: u8,
) -> Option<u32> {
    start_address.checked_add(u32::from(transfer_number).checked_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())?)
}

fn instruction_source_is_dma_quiet(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. } => true,
        GbaMachineArm7tdmiInstructionExecutionSource::Standard
        | GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_) => instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction),
    }
}

fn instruction_is_branch_runtime_proof_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.hle_software_interrupt_candidate() || decoded_instruction.flags.slow_path_required() {
        return false;
    }

    matches!(
        decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmBranch | DecodedHandlerKind::ThumbBranch
    )
}

fn instruction_is_thumb_register_control_transfer_runtime_proof_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.hle_software_interrupt_candidate() || decoded_instruction.flags.slow_path_required() {
        return false;
    }

    decoded_instruction.handler_kind == DecodedHandlerKind::ThumbRegisterOperation && decoded_instruction.flags.writes_program_counter_candidate()
}

fn instruction_is_read_only_memory_runtime_proof_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.hle_software_interrupt_candidate()
        || decoded_instruction.flags.slow_path_required()
        || decoded_instruction.flags.writes_program_counter_candidate()
    {
        return false;
    }

    decoded_instruction
        .flags
        .read_only_memory_runtime_proof_candidate()
}

fn instruction_completes_no_bios_irq_handler_return(instruction_step: &GbaMachineArm7tdmiInstructionStep) -> bool {
    instruction_step.execution_mode() == emulation_arm_core::ArmExecutionMode::Arm
        && instruction_step.instruction_address() == GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS
        && instruction_step.opcode_bits() == GBA_HLE_IRQ_RETURN_OPCODE
}

fn record_machine_active_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    step_outcome.machine_active_cycle_count = step_outcome
        .machine_active_cycle_count
        .checked_add(additional_active_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI active cycle count overflowed during machine stepping"))?;

    Ok(())
}

fn consume_machine_active_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    record_machine_active_cycles(step_outcome, additional_active_cycle_count)?;
    advance_machine_elapsed_cycles(machine, additional_active_cycle_count)?;
    consume_arm7tdmi_irq_entry_delay_cycles(machine, additional_active_cycle_count);

    Ok(())
}

fn elapsed_active_cycle_count_through_event(
    active_cycle_count_before_chunk: u32,
    chunk_active_cycle_count: u32,
    remaining_active_cycle_count_after_event: u32,
    overflow_message: &str,
) -> Result<u32, DolrusError> {
    let elapsed_active_cycle_count_within_chunk = chunk_active_cycle_count
        .checked_sub(remaining_active_cycle_count_after_event)
        .ok_or_else(|| DolrusError::new("gba machine event cycle count underflowed within a runtime chunk"))?;
    active_cycle_count_before_chunk
        .checked_add(elapsed_active_cycle_count_within_chunk)
        .ok_or_else(|| DolrusError::new(overflow_message))
}

fn advance_machine_elapsed_cycles(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
) -> Result<(), DolrusError> {
    if machine.memory_map.advance_cartridge_cycles(elapsed_cycles)? {
        machine.clear_machine_owned_game_pak_fetch_state();
    }

    Ok(())
}

fn batchable_instruction_runtime_quiet_window(
    machine: &mut GbaMachine,
    available_cycles: u32,
    batched_instruction_runtime_cycle_count: u32,
    cached_quiet_window: &mut GbaMachineLocalQuietWindowProof,
    runtime_prebatchable_candidate: bool,
) -> Result<Option<GbaMachineLocalQuietWindowProof>, DolrusError> {
    if batched_instruction_runtime_cycle_count != 0 {
        return Ok(Some(*cached_quiet_window));
    }
    if !runtime_prebatchable_candidate {
        *cached_quiet_window = GbaMachineLocalQuietWindowProof::default();
        return Ok(None);
    }
    if cached_quiet_window.cycle_count() != 0 {
        return Ok(Some(*cached_quiet_window));
    }

    *cached_quiet_window = machine_local_runtime_quiet_window(machine, available_cycles)?;
    Ok(Some(*cached_quiet_window))
}

fn instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.writes_program_counter_candidate()
        || decoded_instruction.flags.control_transfer_candidate()
        || decoded_instruction.flags.hle_software_interrupt_candidate()
        || decoded_instruction.flags.slow_path_required()
    {
        return false;
    }

    matches!(
        decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmMultiply
            | DecodedHandlerKind::ArmProgramStatusTransfer
            | DecodedHandlerKind::ArmDataProcessingImmediate
            | DecodedHandlerKind::ArmDataProcessingRegister
            | DecodedHandlerKind::ThumbRegisterOperation
            | DecodedHandlerKind::ThumbAddressOperation
            | DecodedHandlerKind::ThumbDataProcessing
    )
}

const fn instruction_runtime_quiet_window_allows_prebatching(quiet_window: GbaMachineLocalQuietWindowProof) -> bool {
    quiet_window.cycle_count() > 1
}

fn instruction_runtime_batch_fits_within_deadline(
    batched_instruction_runtime_cycle_count: u32,
    instruction_cycle_count: u32,
    batch_deadline_cycle_count: u32,
) -> Result<bool, DolrusError> {
    Ok(batched_instruction_runtime_cycle_count
        .checked_add(instruction_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine batched runtime instruction cycle count overflowed while checking the active deadline"))?
        <= batch_deadline_cycle_count)
}

fn flush_batched_instruction_runtime_cycles(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_instruction_runtime_cycle_count: &mut u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    if *batched_instruction_runtime_cycle_count == 0 {
        return Ok(());
    }

    service_runtime_step_cycles_with_proven_quiet_window(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        *batched_instruction_runtime_cycle_count,
        step_collection,
        None,
    )?;
    *batched_instruction_runtime_cycle_count = 0;
    Ok(())
}

fn flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_instruction_runtime_cycle_count: &mut u32,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: &mut GbaMachineLocalQuietWindowProof,
) -> Result<(), DolrusError> {
    if *batched_instruction_runtime_cycle_count == 0 {
        return Ok(());
    }

    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        *batched_instruction_runtime_cycle_count,
        step_collection,
        Some(proven_quiet_window),
        None,
        Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::BatchedInstructionRuntime),
    )?;
    *batched_instruction_runtime_cycle_count = 0;
    Ok(())
}

fn flush_runtime_safe_active_block_tail_active_cycles(
    machine: &mut GbaMachine,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    batched_active_cycle_count: &mut u32,
) -> Result<(), DolrusError> {
    if *batched_active_cycle_count == 0 {
        return Ok(());
    }

    consume_machine_active_cycles(machine, arm7tdmi_step_summary, *batched_active_cycle_count)?;
    #[cfg(test)]
    {
        machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count = machine
            .arm7tdmi_runtime_safe_active_block_active_cycle_flush_count
            .saturating_add(1);
    }
    *batched_active_cycle_count = 0;
    Ok(())
}

fn record_low_power_or_idle_machine_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    machine: &GbaMachine,
    remaining_available_cycles: u32,
) -> Result<(), DolrusError> {
    let active_cycle_count = active_cycle_count_for_low_power_or_idle_machine(machine, remaining_available_cycles);

    record_machine_active_cycles(step_outcome, active_cycle_count)
}

fn active_cycle_count_for_low_power_or_idle_machine(
    machine: &GbaMachine,
    remaining_available_cycles: u32,
) -> u32 {
    match machine.arm7tdmi_low_power_state {
        Some(GbaMachineArm7tdmiLowPowerState::Stop) => 0,
        Some(GbaMachineArm7tdmiLowPowerState::Halt) | None => remaining_available_cycles,
    }
}

fn execute_runtime_safe_active_block_tail_loop(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    available_cycles: &mut u32,
    batched_instruction_runtime_cycle_count: &mut u32,
    batched_instruction_runtime_deadline_cycle_count: u32,
    batched_instruction_runtime_quiet_window: &mut GbaMachineLocalQuietWindowProof,
    step_collection: GbaMachineStepCollection,
    mut active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    mut remaining_op_count: u16,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let mut batched_active_cycle_count = 0u32;
    let mut register_only_run_setup_is_trusted = false;
    let mut observed_direct_safe_memory_plan_run_remaining_op_count = 0u16;
    loop {
        let direct_safe_memory_plan_run_continuation_is_trusted = observed_direct_safe_memory_plan_run_remaining_op_count != 0;
        let current_register_only_run_setup_is_trusted = if direct_safe_memory_plan_run_continuation_is_trusted {
            false
        } else {
            core::mem::take(&mut register_only_run_setup_is_trusted)
        };
        let runtime_safe_tail_run_step = if direct_safe_memory_plan_run_continuation_is_trusted {
            None
        } else {
            let runtime_safe_run_cycle_budget = batched_instruction_runtime_deadline_cycle_count
                .saturating_sub(*batched_instruction_runtime_cycle_count)
                .min(*available_cycles);
            machine.execute_register_only_cached_arm7tdmi_active_block_tail_run(
                active_block_tail_cursor,
                runtime_safe_run_cycle_budget,
                remaining_op_count,
                current_register_only_run_setup_is_trusted,
            )?
        };
        if let Some(runtime_safe_tail_run_step) = runtime_safe_tail_run_step {
            observed_direct_safe_memory_plan_run_remaining_op_count = 0;
            let run_cycle_count = runtime_safe_tail_run_step.cycle_count();
            if run_cycle_count == 0 {
                return Err(DolrusError::new("gba machine ARM7TDMI timing recorded a zero-cycle runtime-safe tail run"));
            }
            #[cfg(test)]
            {
                machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count = machine
                    .arm7tdmi_runtime_safe_active_block_loop_instruction_count
                    .saturating_add(runtime_safe_tail_run_step.executed_instruction_count());
            }
            arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
                .executed_instruction_count
                .checked_add(runtime_safe_tail_run_step.executed_instruction_count())
                .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during runtime-safe tail run"))?;

            let consumed_run_cycle_count = run_cycle_count.min(*available_cycles);
            batched_active_cycle_count = batched_active_cycle_count
                .checked_add(consumed_run_cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine runtime-safe tail active cycle count overflowed"))?;
            let run_fits_batch = run_cycle_count <= *available_cycles
                && instruction_runtime_batch_fits_within_deadline(
                    *batched_instruction_runtime_cycle_count,
                    run_cycle_count,
                    batched_instruction_runtime_deadline_cycle_count,
                )?;
            if run_fits_batch {
                *batched_instruction_runtime_cycle_count = batched_instruction_runtime_cycle_count
                    .checked_add(run_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine batched runtime-safe tail run cycle count overflowed"))?;
            } else {
                flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                machine
                    .arm7tdmi_performance_counters
                    .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::RuntimeBoundaryDeadline);
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut *batched_instruction_runtime_quiet_window,
                )?;
                service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    consumed_run_cycle_count,
                    step_collection,
                    Some(&mut *batched_instruction_runtime_quiet_window),
                    None,
                    Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::RuntimeSafeTailRun),
                )?;
            }

            if run_cycle_count > *available_cycles {
                machine.arm7tdmi_cycle_overrun = run_cycle_count - *available_cycles;
                *available_cycles = 0;
                flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut *batched_instruction_runtime_quiet_window,
                )?;
                return Ok(None);
            }

            *available_cycles -= run_cycle_count;
            let executed_run_op_count = u16::try_from(runtime_safe_tail_run_step.executed_instruction_count())
                .map_err(|_| DolrusError::new("gba machine runtime-safe tail run instruction count exceeded tail op range"))?;
            remaining_op_count = remaining_op_count.saturating_sub(executed_run_op_count);
            if !run_fits_batch {
                return next_active_block_tail_execution_source_from_carried_cursor(
                    machine,
                    runtime_safe_tail_run_step.next_tail_cursor(),
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    Some(&mut *batched_instruction_runtime_quiet_window),
                );
            }
            if *batched_instruction_runtime_cycle_count != 0 && *batched_instruction_runtime_cycle_count == batched_instruction_runtime_deadline_cycle_count {
                flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut *batched_instruction_runtime_quiet_window,
                )?;
                if *available_cycles == 0 {
                    return Ok(None);
                }
                return next_active_block_tail_execution_source_from_carried_cursor(
                    machine,
                    runtime_safe_tail_run_step.next_tail_cursor(),
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    Some(&mut *batched_instruction_runtime_quiet_window),
                );
            }

            if *available_cycles == 0 {
                flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut *batched_instruction_runtime_quiet_window,
                )?;
                return Ok(None);
            }

            let Some(next_cursor) = runtime_safe_tail_run_step.next_tail_cursor() else {
                flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut *batched_instruction_runtime_quiet_window,
                )?;
                return Ok(None);
            };
            if remaining_op_count == 0 {
                let next_remaining_op_count = next_cursor.remaining_runtime_safe_op_count();
                if next_remaining_op_count != 0 {
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_register_run_stitch();
                    active_block_tail_cursor = next_cursor;
                    remaining_op_count = next_remaining_op_count;
                    register_only_run_setup_is_trusted = true;
                    continue;
                }
                flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                return Ok(Some(active_block_tail_execution_source_from_cursor(next_cursor)));
            }

            active_block_tail_cursor = next_cursor;
            register_only_run_setup_is_trusted = true;
            continue;
        }

        let runtime_safe_tail_step_used_direct_safe_memory_plan = active_block_tail_cursor.memory_plan_kind() != GbaMachineArm7tdmiBlockMemoryPlanKind::None;
        let direct_safe_memory_plan_run_candidate_op_count = if runtime_safe_tail_step_used_direct_safe_memory_plan {
            active_block_tail_cursor.remaining_direct_safe_memory_plan_run_op_count()
        } else {
            0
        };
        let runtime_safe_tail_step = if runtime_safe_tail_step_used_direct_safe_memory_plan {
            match machine.execute_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(active_block_tail_cursor)? {
                Some(direct_safe_step) => {
                    if direct_safe_memory_plan_run_candidate_op_count > observed_direct_safe_memory_plan_run_remaining_op_count {
                        machine
                            .arm7tdmi_performance_counters
                            .record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(direct_safe_memory_plan_run_candidate_op_count);
                        observed_direct_safe_memory_plan_run_remaining_op_count = direct_safe_memory_plan_run_candidate_op_count;
                    }
                    Some(direct_safe_step)
                }
                None => {
                    flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                    return Ok(Some(GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(
                        active_block_tail_cursor,
                    )));
                }
            }
        } else {
            observed_direct_safe_memory_plan_run_remaining_op_count = 0;
            execute_next_runtime_safe_active_block_tail_instruction(machine, active_block_tail_cursor)?
        };

        let Some(runtime_safe_tail_step) = runtime_safe_tail_step else {
            flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
            machine
                .arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
                &mut *batched_instruction_runtime_quiet_window,
            )?;
            return Ok(None);
        };
        let (instruction_step, next_tail_cursor) = runtime_safe_tail_step.into_parts();
        #[cfg(test)]
        {
            machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count = machine
                .arm7tdmi_runtime_safe_active_block_loop_instruction_count
                .saturating_add(1);
        }

        if instruction_step.cycle_count() == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle runtime-safe tail instruction",
            ));
        }
        arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
            .executed_instruction_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during runtime-safe tail looping"))?;

        if instruction_step.audio_mmio_replay_plan().is_some() {
            return Err(DolrusError::new(
                "gba machine runtime-safe active-tail loop unexpectedly produced an audio MMIO replay plan",
            ));
        }

        let consumed_instruction_cycle_count = instruction_step.cycle_count().min(*available_cycles);
        batched_active_cycle_count = batched_active_cycle_count
            .checked_add(consumed_instruction_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine runtime-safe tail active cycle count overflowed"))?;
        if instruction_runtime_batch_fits_within_deadline(
            *batched_instruction_runtime_cycle_count,
            instruction_step.cycle_count(),
            batched_instruction_runtime_deadline_cycle_count,
        )? && instruction_step.cycle_count() <= *available_cycles
        {
            *batched_instruction_runtime_cycle_count = batched_instruction_runtime_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine batched runtime-safe tail cycle count overflowed"))?;
        } else {
            flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
            machine
                .arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::RuntimeBoundaryDeadline);
            flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
                &mut *batched_instruction_runtime_quiet_window,
            )?;
            service_instruction_runtime_boundaries(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &instruction_step,
                Some(active_block_tail_cursor.decoded_instruction().handler_kind),
                None,
                consumed_instruction_cycle_count,
                None,
                step_collection,
                Some(&mut *batched_instruction_runtime_quiet_window),
            )?;
        }

        if instruction_completes_no_bios_irq_handler_return(&instruction_step) {
            machine.no_bios_irq_handler_active = false;
            if !machine.complete_pending_no_bios_intr_wait_after_irq_handler_return()? {
                flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
                flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    batched_instruction_runtime_cycle_count,
                    step_collection,
                    &mut *batched_instruction_runtime_quiet_window,
                )?;
                return Ok(None);
            }
        }

        if instruction_step.cycle_count() > *available_cycles {
            machine.arm7tdmi_cycle_overrun = instruction_step.cycle_count() - *available_cycles;
            *available_cycles = 0;
            flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
            flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
                &mut *batched_instruction_runtime_quiet_window,
            )?;
            return Ok(None);
        }

        *available_cycles -= instruction_step.cycle_count();
        if *batched_instruction_runtime_cycle_count != 0 && *batched_instruction_runtime_cycle_count == batched_instruction_runtime_deadline_cycle_count {
            flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
            flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
                &mut *batched_instruction_runtime_quiet_window,
            )?;
            return Ok(None);
        }

        if *available_cycles == 0 {
            flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
            flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
                &mut *batched_instruction_runtime_quiet_window,
            )?;
            return Ok(None);
        }

        remaining_op_count = remaining_op_count.saturating_sub(1);
        observed_direct_safe_memory_plan_run_remaining_op_count = observed_direct_safe_memory_plan_run_remaining_op_count.saturating_sub(1);
        if let Some(next_cursor) = next_tail_cursor {
            if remaining_op_count > 0 {
                active_block_tail_cursor = next_cursor;
                register_only_run_setup_is_trusted = true;
                continue;
            }

            let next_remaining_op_count = next_cursor.remaining_runtime_safe_op_count();
            if next_remaining_op_count != 0 {
                if runtime_safe_tail_step_used_direct_safe_memory_plan {
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_direct_safe_instruction_stitch();
                } else {
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_generic_instruction_stitch();
                }
                active_block_tail_cursor = next_cursor;
                remaining_op_count = next_remaining_op_count;
                register_only_run_setup_is_trusted = true;
                continue;
            }
        } else if remaining_op_count > 0 {
            flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
            flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
                &mut *batched_instruction_runtime_quiet_window,
            )?;
            return Ok(None);
        }

        flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, &mut batched_active_cycle_count)?;
        return next_active_block_tail_execution_source_from_carried_cursor(
            machine,
            next_tail_cursor,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            batched_instruction_runtime_cycle_count,
            step_collection,
            Some(&mut *batched_instruction_runtime_quiet_window),
        );
    }
}

fn next_active_block_tail_execution_source_from_carried_cursor(
    machine: &mut GbaMachine,
    active_block_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_instruction_runtime_cycle_count: &mut u32,
    step_collection: GbaMachineStepCollection,
    batched_instruction_runtime_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let Some(active_block_tail_cursor) = active_block_tail_cursor else {
        if let Some(batched_instruction_runtime_quiet_window) = batched_instruction_runtime_quiet_window {
            flush_batched_instruction_runtime_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
                batched_instruction_runtime_quiet_window,
            )?;
        } else {
            flush_batched_instruction_runtime_cycles(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                batched_instruction_runtime_cycle_count,
                step_collection,
            )?;
        }
        return Ok(None);
    };
    Ok(Some(active_block_tail_execution_source_from_cursor(active_block_tail_cursor)))
}

fn try_execute_next_active_block_tail_instruction(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
    if machine
        .arm7tdmi_register_file()
        .program_status_register()
        .try_privilege_mode()?
        == ArmPrivilegeMode::Irq
    {
        machine.arm7tdmi_low_power_state = None;
    }

    if machine.arm7tdmi_low_power_state.is_some() {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    synchronize_arm7tdmi_irq_entry_delay(machine)?;
    if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    machine.execute_next_arm7tdmi_instruction_from_active_block_tail_cursor(active_block_tail_cursor)
}

fn execute_next_runtime_safe_active_block_tail_instruction(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
    machine.execute_next_runtime_safe_arm7tdmi_instruction_from_active_block_tail_cursor(active_block_tail_cursor)
}

fn try_execute_next_trusted_active_block_tail_instruction(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
    if machine
        .arm7tdmi_register_file()
        .program_status_register()
        .try_privilege_mode()?
        == ArmPrivilegeMode::Irq
    {
        machine.arm7tdmi_low_power_state = None;
    }

    if machine.arm7tdmi_low_power_state.is_some() {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    synchronize_arm7tdmi_irq_entry_delay(machine)?;
    if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    machine.execute_next_trusted_arm7tdmi_instruction_from_active_block_tail_cursor(active_block_tail_cursor)
}

fn consume_cycles_until_irq_entry_deadline_if_due(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    available_cycles: &mut u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    let Some(remaining_irq_entry_delay_cycle_count) = irq_entry_delay_cycles_until_next_runtime_boundary(machine)? else {
        return Ok(());
    };
    if remaining_irq_entry_delay_cycle_count == 0 || remaining_irq_entry_delay_cycle_count > *available_cycles {
        return Ok(());
    }

    consume_machine_active_cycles(machine, arm7tdmi_step_summary, remaining_irq_entry_delay_cycle_count)?;
    let mut irq_entry_deadline_quiet_window = GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(
        remaining_irq_entry_delay_cycle_count,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
    ));
    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        remaining_irq_entry_delay_cycle_count,
        step_collection,
        Some(&mut irq_entry_deadline_quiet_window),
        None,
        Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::IrqEntryDeadline),
    )?;
    *available_cycles -= remaining_irq_entry_delay_cycle_count;
    Ok(())
}

fn service_runtime_step_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    service_runtime_step_cycles_with_proven_quiet_window(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
        None,
    )
}

fn service_runtime_step_cycles_with_proven_quiet_window(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<(), DolrusError> {
    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
        proven_quiet_window,
        None,
        None,
    )
}

fn service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    mut active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
    rejected_proof_handler_kind: Option<DecodedHandlerKind>,
    rejected_proof_source: Option<GbaMachineArm7tdmiRejectedProofRuntimeFlushSource>,
) -> Result<(), DolrusError> {
    let mut had_proven_quiet_window = proven_quiet_window.is_some();
    let mut rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::Unknown;
    if let Some(proven_quiet_window) = proven_quiet_window {
        if active_cycle_count != 0 && *proven_quiet_window == GbaMachineLocalQuietWindowProof::default() {
            *proven_quiet_window = machine_local_runtime_quiet_window(machine, active_cycle_count)?;
        }

        if proven_quiet_window.proves_eventless_runtime_advance(active_cycle_count) {
            if live_eventless_runtime_advance_is_safe(machine, active_cycle_count) {
                service_eventless_runtime_advance(machine, step_outcome, runtime_boundary_accumulator, active_cycle_count, step_collection)?;
                proven_quiet_window.consume_runtime_advance(active_cycle_count);
                #[cfg(test)]
                {
                    machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count = machine
                        .arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count
                        .saturating_add(1);
                }
                machine
                    .arm7tdmi_performance_counters
                    .record_proven_eventless_runtime_flush();
                return Ok(());
            }
            rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::EventlessLiveMismatch;
        }

        if let Some(boundary_reasons) = proven_quiet_window.eventful_stopping_reasons_at_exact_boundary(active_cycle_count) {
            let eventless_advance_cycle_count = active_cycle_count - 1;
            let eventless_prefix_is_safe = eventless_advance_cycle_count == 0
                || live_eventless_runtime_advance_cycle_count(machine, eventless_advance_cycle_count) == Some(eventless_advance_cycle_count);
            if !eventless_prefix_is_safe {
                rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::ExactBoundaryPrefixMismatch;
                if step_collection.collect_runtime_boundary_diagnostics() {
                    step_outcome.record_runtime_boundary_failed_eventless_advance();
                }
            } else {
                if eventless_advance_cycle_count != 0 {
                    service_eventless_runtime_advance(
                        machine,
                        step_outcome,
                        runtime_boundary_accumulator,
                        eventless_advance_cycle_count,
                        step_collection,
                    )?;
                    proven_quiet_window.consume_runtime_advance(eventless_advance_cycle_count);
                }
                service_recorded_exact_runtime_boundary_cycle(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    boundary_reasons,
                    0,
                    step_collection,
                )?;
                proven_quiet_window.consume_runtime_advance(1);
                #[cfg(test)]
                {
                    machine.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count = machine
                        .arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count
                        .saturating_add(1);
                }
                machine
                    .arm7tdmi_performance_counters
                    .record_proven_exact_boundary_runtime_flush();
                return Ok(());
            }
        }

        if let Some(boundary_reasons) = proven_quiet_window.eventful_stopping_reasons_within_runtime_advance(active_cycle_count) {
            let boundary_cycle_count = proven_quiet_window.cycle_count();
            let eventless_advance_cycle_count = boundary_cycle_count - 1;
            let eventless_prefix_is_safe = eventless_advance_cycle_count == 0
                || live_eventless_runtime_advance_cycle_count(machine, eventless_advance_cycle_count) == Some(eventless_advance_cycle_count);
            if !eventless_prefix_is_safe {
                rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::InnerBoundaryPrefixMismatch;
                if step_collection.collect_runtime_boundary_diagnostics() {
                    step_outcome.record_runtime_boundary_failed_eventless_advance();
                }
            } else {
                if eventless_advance_cycle_count != 0 {
                    service_eventless_runtime_advance(
                        machine,
                        step_outcome,
                        runtime_boundary_accumulator,
                        eventless_advance_cycle_count,
                        step_collection,
                    )?;
                    proven_quiet_window.consume_runtime_advance(eventless_advance_cycle_count);
                }

                let remaining_cycles_after_boundary = active_cycle_count - boundary_cycle_count;
                service_recorded_exact_runtime_boundary_cycle(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    boundary_reasons,
                    remaining_cycles_after_boundary,
                    step_collection,
                )?;
                proven_quiet_window.consume_runtime_advance(1);
                #[cfg(test)]
                {
                    machine.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count = machine
                        .arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count
                        .saturating_add(1);
                }
                machine
                    .arm7tdmi_performance_counters
                    .record_proven_exact_boundary_runtime_flush();

                if live_eventless_runtime_advance_is_safe(machine, remaining_cycles_after_boundary) {
                    service_eventless_runtime_advance(
                        machine,
                        step_outcome,
                        runtime_boundary_accumulator,
                        remaining_cycles_after_boundary,
                        step_collection,
                    )?;
                    *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                    return Ok(());
                }

                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                return service_runtime_step_cycles(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    remaining_cycles_after_boundary,
                    step_collection,
                );
            }
        }

        if proven_quiet_window.stopping_reasons.is_none() && proven_quiet_window.cycle_count != 0 && proven_quiet_window.cycle_count < active_cycle_count {
            if let Some(proven_prefix_cycle_count) = live_eventless_runtime_advance_cycle_count(machine, proven_quiet_window.cycle_count)
                && proven_prefix_cycle_count != 0
            {
                service_eventless_runtime_advance(machine, step_outcome, runtime_boundary_accumulator, proven_prefix_cycle_count, step_collection)?;
                proven_quiet_window.consume_runtime_advance(proven_prefix_cycle_count);
                active_cycle_count -= proven_prefix_cycle_count;
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                had_proven_quiet_window = false;
            } else {
                rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::EventlessLiveMismatch;
            }
        }

        if rejected_proof_reason == GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::Unknown {
            rejected_proof_reason = match proven_quiet_window.stopping_reasons {
                Some(stopping_reasons) if stopping_reasons.contains_scheduler_only_runtime_boundary() => {
                    GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::NonCarriableSchedulerBoundary
                }
                _ => GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::ProofDoesNotCoverSpan,
            };
        }
        *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
    }

    machine
        .arm7tdmi_performance_counters
        .record_generic_runtime_flush();
    if had_proven_quiet_window {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof();
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_reason(rejected_proof_reason);
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_source(
                rejected_proof_source.unwrap_or(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::Unknown),
            );
        record_generic_runtime_flush_after_rejected_proof_handler(machine, rejected_proof_handler_kind);
    } else {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof();
    }
    let quiet_window = machine_local_runtime_quiet_window(machine, active_cycle_count)?;
    if quiet_window.reaches_request_cap(active_cycle_count) && live_eventless_runtime_advance_is_safe(machine, active_cycle_count) {
        return service_eventless_runtime_advance(machine, step_outcome, runtime_boundary_accumulator, active_cycle_count, step_collection);
    }

    if let Some(eventless_advance_cycle_count) = quiet_window.eventless_prefix_before_eventful_boundary() {
        if let Some(eventless_advance_cycle_count) = live_eventless_runtime_advance_cycle_count(machine, eventless_advance_cycle_count) {
            if eventless_advance_cycle_count == 0 {
                if step_collection.collect_runtime_boundary_diagnostics() {
                    step_outcome.record_runtime_boundary_failed_eventless_advance();
                }
            } else {
                if step_collection.collect_runtime_boundary_diagnostics() {
                    step_outcome.record_runtime_boundary_failed_eventless_advance();
                }
                service_eventless_runtime_advance(
                    machine,
                    step_outcome,
                    runtime_boundary_accumulator,
                    eventless_advance_cycle_count,
                    step_collection,
                )?;
                active_cycle_count -= eventless_advance_cycle_count;
            }
        } else if step_collection.collect_runtime_boundary_diagnostics() {
            step_outcome.record_runtime_boundary_failed_eventless_advance();
        }
    } else if let Some(eventless_advance_cycle_count) = resolve_eventless_runtime_advance_cycle_count(machine, active_cycle_count)? {
        if eventless_advance_cycle_count == active_cycle_count {
            return service_eventless_runtime_advance(machine, step_outcome, runtime_boundary_accumulator, active_cycle_count, step_collection);
        }

        if eventless_advance_cycle_count != 0 {
            if step_collection.collect_runtime_boundary_diagnostics() {
                step_outcome.record_runtime_boundary_failed_eventless_advance();
            }
            service_eventless_runtime_advance(
                machine,
                step_outcome,
                runtime_boundary_accumulator,
                eventless_advance_cycle_count,
                step_collection,
            )?;
            active_cycle_count -= eventless_advance_cycle_count;
        } else if step_collection.collect_runtime_boundary_diagnostics() {
            step_outcome.record_runtime_boundary_failed_eventless_advance();
        }
    } else if step_collection.collect_runtime_boundary_diagnostics() {
        step_outcome.record_runtime_boundary_failed_eventless_advance();
    }

    while active_cycle_count != 0 {
        exact_eventless_runtime_boundary_is_due(machine)?;

        let Some(next_boundary) = next_eventless_runtime_boundary(machine)? else {
            let next_chunk = step_runtime_hardware_chunk(machine, active_cycle_count)?;
            if next_chunk.is_eventless() {
                if step_collection.collect_runtime_boundary_diagnostics() {
                    step_outcome.record_runtime_boundary_eventless_advance(next_chunk.active_cycle_count);
                }
                return runtime_boundary_accumulator.record_serviced_eventless_cycles(next_chunk.active_cycle_count);
            }

            return runtime_boundary_accumulator.record_hardware_boundary_chunk(
                arm7tdmi_step_summary,
                step_outcome,
                next_chunk,
                machine.runtime_scratch.runtime_timer_overflow_cycle_counts(),
                step_collection,
                true,
            );
        };
        if next_boundary.cycle_count <= 1 {
            service_recorded_exact_runtime_boundary_cycle(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                next_boundary.reasons,
                active_cycle_count - 1,
                step_collection,
            )?;
            active_cycle_count -= 1;
            continue;
        }

        let Some(eventless_advance_cycle_count) = live_eventless_runtime_advance_cycle_count(machine, active_cycle_count.min(next_boundary.cycle_count - 1))
        else {
            service_recorded_exact_runtime_boundary_cycle(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                next_boundary.reasons,
                active_cycle_count - 1,
                step_collection,
            )?;
            active_cycle_count -= 1;
            continue;
        };
        advance_eventless_runtime_cycles(machine, eventless_advance_cycle_count)?;
        if step_collection.collect_runtime_boundary_diagnostics() {
            step_outcome.record_runtime_boundary_eventless_advance(eventless_advance_cycle_count);
        }
        runtime_boundary_accumulator.record_serviced_eventless_cycles(eventless_advance_cycle_count)?;
        active_cycle_count -= eventless_advance_cycle_count;

        if active_cycle_count == 0 {
            break;
        }

        service_recorded_exact_runtime_boundary_cycle(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            next_boundary.reasons,
            active_cycle_count - 1,
            step_collection,
        )?;
        active_cycle_count -= 1;
    }

    Ok(())
}

fn service_recorded_exact_runtime_boundary_cycle(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
    remaining_cycles_after_boundary: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    machine
        .arm7tdmi_performance_counters
        .record_exact_runtime_boundary_cycle();
    let next_chunk = service_exact_runtime_boundary_cycle(
        machine,
        boundary_reasons,
        remaining_cycles_after_boundary,
        step_collection.collect_dma_service_diagnostics(),
    )?;
    if step_collection.collect_runtime_boundary_diagnostics() {
        step_outcome.record_runtime_boundary_exact_cycle();
        record_runtime_boundary_reason_diagnostics(step_outcome, boundary_reasons);
    }
    if next_chunk.is_eventless() {
        runtime_boundary_accumulator.record_serviced_eventless_cycles(next_chunk.active_cycle_count)?;
    } else {
        runtime_boundary_accumulator.record_hardware_boundary_chunk(
            arm7tdmi_step_summary,
            step_outcome,
            next_chunk,
            machine.runtime_scratch.runtime_timer_overflow_cycle_counts(),
            step_collection,
            false,
        )?;
    }

    Ok(())
}

fn service_eventless_runtime_advance(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    advance_eventless_runtime_cycles(machine, active_cycle_count)?;
    if step_collection.collect_runtime_boundary_diagnostics() {
        step_outcome.record_runtime_boundary_eventless_advance(active_cycle_count);
    }
    runtime_boundary_accumulator.record_serviced_eventless_cycles(active_cycle_count)?;

    Ok(())
}

fn record_runtime_boundary_reason_diagnostics(
    step_outcome: &mut GbaMachineStepOutcome,
    boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
) {
    for boundary_reason in [
        GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
        GbaMachineRuntimeBoundaryReason::AudioSample,
        GbaMachineRuntimeBoundaryReason::TimerOverflow,
        GbaMachineRuntimeBoundaryReason::SerialTransfer,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
        GbaMachineRuntimeBoundaryReason::LowPowerWake,
        GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite,
    ] {
        if boundary_reasons.contains(boundary_reason) {
            step_outcome.record_runtime_boundary_exact_cycle_reason(boundary_reason.diagnostic_reason());
        }
    }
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

fn service_instruction_runtime_boundaries(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    decoded_handler_kind: Option<DecodedHandlerKind>,
    no_proof_thumb_load_store_diagnostic: Option<GbaMachineArm7tdmiNoProofThumbLoadStoreDiagnostic>,
    active_cycle_count: u32,
    post_instruction_dma_service_summary: Option<GbaMachineDmaServiceSummary>,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<(), DolrusError> {
    if active_cycle_count == 0 {
        return Ok(());
    }
    let Some(audio_mmio_replay_plan) = instruction_step.audio_mmio_replay_plan() else {
        if post_instruction_dma_service_summary.is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.matches_idle_summary())
        {
            if let Some(proven_quiet_window) = proven_quiet_window {
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
            }
            machine
                .arm7tdmi_performance_counters
                .record_generic_runtime_flush_after_post_instruction_dma();
            record_generic_runtime_flush_without_proof_diagnostics(machine, decoded_handler_kind, no_proof_thumb_load_store_diagnostic);
            return service_runtime_step_cycles(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                active_cycle_count,
                step_collection,
            );
        }
        if proven_quiet_window.is_none() {
            record_generic_runtime_flush_without_proof_diagnostics(machine, decoded_handler_kind, no_proof_thumb_load_store_diagnostic);
        }
        return service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
            proven_quiet_window,
            decoded_handler_kind,
            Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::InstructionRuntime),
        );
    };
    if post_instruction_dma_service_summary
        .is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.audio_mmio_timed_replay_safe())
        || !audio_mmio_replay_plan.replay_is_safe()
    {
        if let Some(proven_quiet_window) = proven_quiet_window {
            *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
        }
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_audio_replay_unsafe();
        record_generic_runtime_flush_without_proof_diagnostics(machine, decoded_handler_kind, no_proof_thumb_load_store_diagnostic);
        return service_runtime_step_cycles(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
        );
    }
    if let Some(proven_quiet_window) = proven_quiet_window {
        *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
    }

    replay_instruction_audio_mmio_timed_step(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_plan,
        active_cycle_count,
        step_collection,
    )?;
    if active_cycle_count == instruction_step.cycle_count() {
        return Ok(());
    }
    if machine.arm7tdmi_audio_mmio_replay_overrun.is_some() {
        return Err(DolrusError::new(
            "gba machine attempted to stage a second audio MMIO replay overrun before the prior replay overrun was consumed",
        ));
    }

    machine.arm7tdmi_audio_mmio_replay_overrun = Some(GbaMachinePendingInstructionAudioMmioReplay::new(
        audio_mmio_replay_plan.clone(),
        instruction_step.cycle_count(),
        active_cycle_count,
    )?);
    machine.invalidate_runtime_audio_mmio_replay_deadline();
    Ok(())
}

fn record_generic_runtime_flush_without_proof_handler(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) {
    if let Some(decoded_handler_kind) = decoded_handler_kind {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_handler(performance_handler_kind(decoded_handler_kind));
    }
}

fn record_generic_runtime_flush_without_proof_diagnostics(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
    no_proof_thumb_load_store_diagnostic: Option<GbaMachineArm7tdmiNoProofThumbLoadStoreDiagnostic>,
) {
    record_generic_runtime_flush_without_proof_handler(machine, decoded_handler_kind);
    if let Some(no_proof_thumb_load_store_diagnostic) = no_proof_thumb_load_store_diagnostic {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_thumb_load_store_shape_diagnostic(
                no_proof_thumb_load_store_diagnostic.raw_opcode_bits,
                no_proof_thumb_load_store_diagnostic.address,
                no_proof_thumb_load_store_diagnostic.access_width,
                no_proof_thumb_load_store_diagnostic.stored_value,
                no_proof_thumb_load_store_diagnostic.dma_pending,
            );
    }
}

fn record_generic_runtime_flush_after_rejected_proof_handler(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) {
    if let Some(decoded_handler_kind) = decoded_handler_kind {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_handler(performance_handler_kind(decoded_handler_kind));
    }
}

fn instruction_audio_mmio_replay_is_allowed(
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    post_instruction_dma_service_summary: GbaMachineDmaServiceSummary,
) -> bool {
    post_instruction_dma_service_summary.audio_mmio_timed_replay_safe()
        && instruction_step
            .audio_mmio_replay_plan()
            .is_some_and(GbaMachineInstructionAudioMmioReplayPlan::replay_is_safe)
}

fn step_runtime_hardware_chunk(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<GbaMachineRuntimeHardwareStep, DolrusError> {
    let (timer_step_chunk, audio_step_chunk) = {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        let timer_step_chunk = machine.timer_controller.step_into_scratch(
            register_bank,
            active_cycle_count,
            &mut machine.runtime_scratch.runtime_timer_overflow_cycle_counts,
        )?;
        let (timer_overflow_cycle_counts, runtime_audio_stereo_sample_scratch) = machine.runtime_scratch.runtime_step_timer_and_audio_scratch();
        let audio_step_chunk = machine.audio_controller.step_cycles_into_scratch(
            register_bank,
            active_cycle_count,
            timer_step_chunk,
            timer_overflow_cycle_counts,
            runtime_audio_stereo_sample_scratch,
        )?;

        (timer_step_chunk, audio_step_chunk)
    };
    let ppu_runtime_step_outcome = step_ppu_and_capture_visible_frame(machine, active_cycle_count)?;
    let serial_step_outcome = machine
        .serial_controller
        .step_local_transfer_cycles_from_local_state(active_cycle_count);

    let runtime_hardware_step = GbaMachineRuntimeHardwareStep::new(
        active_cycle_count,
        timer_step_chunk,
        audio_step_chunk,
        ppu_runtime_step_outcome,
        serial_step_outcome,
    );
    machine.consume_runtime_hardware_chunk_deadline_cycles(active_cycle_count, serviced_eventful_runtime_deadline_sources_for_chunk(&runtime_hardware_step));

    Ok(runtime_hardware_step)
}

fn service_exact_runtime_boundary_cycle(
    machine: &mut GbaMachine,
    mut boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
    remaining_cycles_after_boundary: u32,
    collect_dma_service_diagnostics: bool,
) -> Result<GbaMachineRuntimeHardwareStep, DolrusError> {
    const BOUNDARY_SERVICE_CYCLE_COUNT: u32 = 1;

    if machine.ppu_controller.cycles_until_next_phase_edge() <= BOUNDARY_SERVICE_CYCLE_COUNT {
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge);
    }
    if machine.audio_controller.cycles_until_next_eventless_boundary() <= BOUNDARY_SERVICE_CYCLE_COUNT {
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::AudioSample);
    }
    if machine
        .timer_controller
        .cycles_until_next_eventless_boundary()
        .is_some_and(|cycle_count| cycle_count <= BOUNDARY_SERVICE_CYCLE_COUNT)
    {
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::TimerOverflow);
    }
    let timer_boundary = boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::TimerOverflow);
    let timer_or_audio_boundary = timer_boundary || boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::AudioSample);
    let timer_step_chunk = {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        if timer_boundary {
            machine.timer_controller.step_into_scratch(
                register_bank,
                BOUNDARY_SERVICE_CYCLE_COUNT,
                &mut machine.runtime_scratch.runtime_timer_overflow_cycle_counts,
            )?
        } else {
            machine
                .timer_controller
                .step_eventlessly(register_bank, BOUNDARY_SERVICE_CYCLE_COUNT)?;
            GbaTimerStepChunk::default()
        }
    };
    let timer_overflow_irq_delay_handled_counts_at_exact_boundary = if timer_boundary {
        consume_exact_timer_overflow_cycles_if_irq_delay_was_newly_armed(machine, timer_step_chunk, remaining_cycles_after_boundary)?
    } else {
        [0; GBA_TIMER_COUNT]
    };
    let audio_step_chunk = {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        if timer_or_audio_boundary {
            let (timer_overflow_cycle_counts, runtime_audio_stereo_sample_scratch) = machine.runtime_scratch.runtime_step_timer_and_audio_scratch();
            machine.audio_controller.step_cycles_into_scratch(
                register_bank,
                BOUNDARY_SERVICE_CYCLE_COUNT,
                timer_step_chunk,
                timer_overflow_cycle_counts,
                runtime_audio_stereo_sample_scratch,
            )?
        } else {
            machine
                .audio_controller
                .step_eventlessly(register_bank, BOUNDARY_SERVICE_CYCLE_COUNT)?;
            GbaAudioTimerStepChunk::default()
        }
    };
    let (ppu_runtime_step_outcome, ppu_dma_boundary_summary) = if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge) {
        let irq_delay_was_inactive = machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_none();
        let ppu_runtime_step_outcome = step_ppu_and_capture_visible_frame(machine, BOUNDARY_SERVICE_CYCLE_COUNT)?;
        let ppu_step_outcome = ppu_runtime_step_outcome.ppu_step_outcome;
        if remaining_cycles_after_boundary != 0 {
            if irq_delay_was_inactive
                && machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_some()
                && (ppu_step_outcome.hblank_start_count() != 0 || ppu_step_outcome.vblank_entry_count() != 0 || ppu_step_outcome.vcounter_match_count() != 0)
            {
                consume_arm7tdmi_irq_entry_delay_cycles(machine, remaining_cycles_after_boundary);
            }
        }

        let ppu_dma_boundary_summary = request_ppu_edge_dma_at_exact_boundary(
            machine,
            ppu_runtime_step_outcome,
            remaining_cycles_after_boundary,
            collect_dma_service_diagnostics,
        )?;

        (ppu_runtime_step_outcome, ppu_dma_boundary_summary)
    } else {
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(BOUNDARY_SERVICE_CYCLE_COUNT)?;
        (GbaMachinePpuRuntimeStepOutcome::default(), GbaMachinePpuDmaBoundarySummary::default())
    };
    let serial_step_outcome = service_serial_at_exact_runtime_boundary(machine, boundary_reasons, BOUNDARY_SERVICE_CYCLE_COUNT)?;
    machine.consume_exact_runtime_boundary_cycle(serviced_eventful_runtime_deadline_sources(boundary_reasons));

    Ok(GbaMachineRuntimeHardwareStep::new(
        BOUNDARY_SERVICE_CYCLE_COUNT,
        timer_step_chunk,
        audio_step_chunk,
        ppu_runtime_step_outcome,
        serial_step_outcome,
    )
    .with_ppu_dma_boundary_summary(ppu_dma_boundary_summary)
    .with_timer_overflow_irq_delay_handled_counts_at_exact_boundary(timer_overflow_irq_delay_handled_counts_at_exact_boundary))
}

fn service_serial_at_exact_runtime_boundary(
    machine: &mut GbaMachine,
    boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
    boundary_service_cycle_count: u32,
) -> Result<GbaSerialStepOutcome, DolrusError> {
    if !boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::SerialTransfer)
        && machine
            .serial_controller
            .advance_local_transfer_cycles_eventlessly(boundary_service_cycle_count)
    {
        return Ok(GbaSerialStepOutcome::default());
    }

    Ok(machine
        .serial_controller
        .step_local_transfer_cycles_from_local_state(boundary_service_cycle_count))
}

fn serviced_eventful_runtime_deadline_sources(boundary_reasons: GbaMachineRuntimeBoundaryReasonSet) -> u8 {
    let mut serviced_source_bitmask = 0;
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::AudioSample) || boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::TimerOverflow) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::TimerOverflow) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
    }
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::SerialTransfer) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    serviced_source_bitmask
}

fn serviced_eventful_runtime_deadline_sources_for_chunk(chunk: &GbaMachineRuntimeHardwareStep) -> u8 {
    let mut serviced_source_bitmask = 0;
    if !chunk.ppu_runtime_step_outcome.is_eventless() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if !chunk.timer_step_chunk.is_eventless() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if !chunk.audio_step_chunk.is_eventless() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if chunk.serial_step_outcome.advanced_transfer() || chunk.serial_step_outcome.transfer_ready_to_finish() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    serviced_source_bitmask
}

fn exact_eventless_runtime_boundary_is_due(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    if let Some(cached_boundary) = machine.cached_eventful_runtime_boundary() {
        let Some((cycle_count, due_eventful_source_bitmask)) = cached_boundary else {
            return Ok(false);
        };
        if cycle_count != 0 {
            let live_due_eventful_source_bitmask = live_due_eventful_runtime_deadline_sources(machine);
            if live_due_eventful_source_bitmask != 0 {
                publish_due_runtime_boundary_caches(machine, live_due_eventful_source_bitmask)?;
                return Ok(true);
            }
            return Ok(false);
        }

        publish_due_runtime_boundary_caches(machine, due_eventful_source_bitmask)?;
        return Ok(true);
    }

    let mut due_eventful_source_bitmask = 0;
    if ppu_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if audio_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if timer_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
    }
    if serial_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    if due_eventful_source_bitmask == 0 {
        return Ok(false);
    }

    publish_due_runtime_boundary_caches(machine, due_eventful_source_bitmask)?;
    Ok(true)
}

fn publish_due_runtime_boundary_caches(
    machine: &mut GbaMachine,
    due_eventful_source_bitmask: u8,
) -> Result<(), DolrusError> {
    let mut due_scheduler_source_bitmask = due_eventful_source_bitmask;
    if irq_entry_delay_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_scheduler_source_bitmask |= GbaMachineRuntimeDeadlineSource::IrqDelay.bitmask();
    }
    if audio_mmio_replay_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_scheduler_source_bitmask |= GbaMachineRuntimeDeadlineSource::AudioMmioReplay.bitmask();
    }

    machine.set_cached_eventful_runtime_boundary(Some((0, due_eventful_source_bitmask)));
    machine.set_cached_non_low_power_scheduler_runtime_boundary(Some((0, due_scheduler_source_bitmask)));
    Ok(())
}

fn resolve_eventless_runtime_advance_cycle_count(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<Option<u32>, DolrusError> {
    if active_cycle_count == 0 {
        return Ok(Some(0));
    }
    if let Some(cached_boundary) = machine.cached_eventful_runtime_boundary() {
        return resolve_cached_eventless_runtime_advance_cycle_count(machine, active_cycle_count, cached_boundary);
    }
    // Guard exact-now hardware edges even if a cached positive deadline was left behind by a
    // yet-to-be-audited mutation path. This keeps the eventless fast path conservative while
    // Phase 2 finishes tightening invalidation coverage.
    if exact_eventless_runtime_boundary_is_due(machine)? {
        return Ok(None);
    }

    let Some(next_boundary) = next_eventless_runtime_boundary(machine)? else {
        return Ok(Some(active_cycle_count));
    };
    if next_boundary.cycle_count <= 1 {
        return Ok(None);
    }

    Ok(Some(active_cycle_count.min(next_boundary.cycle_count - 1)))
}

fn resolve_cached_eventless_runtime_advance_cycle_count(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
    cached_boundary: Option<(u32, u8)>,
) -> Result<Option<u32>, DolrusError> {
    let mut current_boundary_and_sources = cached_runtime_boundary_and_sources(cached_boundary);
    record_live_eventful_runtime_boundary_source_candidates(machine, &mut current_boundary_and_sources);
    let Some((current_boundary, source_bitmask)) = current_boundary_and_sources else {
        return Ok(Some(active_cycle_count));
    };
    let cycle_count = current_boundary.cycle_count;
    machine.set_cached_eventful_runtime_boundary(Some((cycle_count, source_bitmask)));
    if cycle_count == 0 {
        publish_due_runtime_boundary_caches(machine, source_bitmask)?;
        return Ok(None);
    }
    if cycle_count == 1 {
        return Ok(None);
    }

    Ok(Some(active_cycle_count.min(cycle_count - 1)))
}

fn advance_eventless_runtime_cycles(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<(), DolrusError> {
    {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        machine
            .timer_controller
            .step_eventlessly(register_bank, active_cycle_count)?;
        machine
            .audio_controller
            .step_eventlessly(register_bank, active_cycle_count)?;
    }
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(active_cycle_count)?;
    machine.consume_eventless_runtime_deadline_cycles(active_cycle_count);

    Ok(())
}

fn try_advance_runtime_eventlessly(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<bool, DolrusError> {
    let Some(eventless_advance_cycle_count) = resolve_eventless_runtime_advance_cycle_count(machine, active_cycle_count)? else {
        return Ok(false);
    };
    if eventless_advance_cycle_count != active_cycle_count {
        return Ok(false);
    }

    advance_eventless_runtime_cycles(machine, active_cycle_count)?;
    Ok(true)
}

fn replay_instruction_audio_mmio_timed_step(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    machine.audio_controller = audio_mmio_replay_plan.audio_controller_snapshot().clone();
    machine.invalidate_runtime_audio_deadline();
    let audio_mmio_snapshot_halfword_scratch = machine
        .runtime_scratch
        .instruction_audio_mmio_snapshot_halfwords();
    restore_audio_mmio_snapshot(
        machine.memory_map.io_register_bank_mut()?,
        audio_mmio_replay_plan.audio_mmio_snapshot(),
        audio_mmio_snapshot_halfword_scratch,
    )?;

    step_instruction_audio_mmio_replay_slice(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_plan,
        0,
        active_cycle_count,
        true,
        step_collection,
    )
}

fn continue_instruction_audio_mmio_timed_step(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    starting_cycle_offset: u32,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    step_instruction_audio_mmio_replay_slice(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_plan,
        starting_cycle_offset,
        active_cycle_count,
        false,
        step_collection,
    )
}

fn step_instruction_audio_mmio_replay_slice(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    starting_cycle_offset: u32,
    active_cycle_count: u32,
    apply_events_at_starting_cycle_offset: bool,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    let ending_cycle_offset = starting_cycle_offset
        .checked_add(active_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine audio MMIO replay slice ending cycle offset overflowed"))?;
    let mut elapsed_step_cycles = starting_cycle_offset;
    let mut write_event_index = first_audio_mmio_replay_write_event_index(
        audio_mmio_replay_plan,
        machine.runtime_scratch.instruction_audio_mmio_write_events(),
        starting_cycle_offset,
        apply_events_at_starting_cycle_offset,
    );

    while let Some(write_event) = audio_mmio_replay_plan.write_event(machine.runtime_scratch.instruction_audio_mmio_write_events(), write_event_index) {
        if write_event.cycle_offset() > ending_cycle_offset {
            break;
        }

        let pre_write_cycle_count = write_event
            .cycle_offset()
            .checked_sub(elapsed_step_cycles)
            .ok_or_else(|| DolrusError::new("gba machine audio MMIO replay cycle offset underflowed"))?;
        service_instruction_audio_mmio_replay_runtime_segment(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            pre_write_cycle_count,
            step_collection,
        )?;
        elapsed_step_cycles = write_event.cycle_offset();

        while let Some(grouped_write_event) =
            audio_mmio_replay_plan.write_event(machine.runtime_scratch.instruction_audio_mmio_write_events(), write_event_index)
        {
            if grouped_write_event.cycle_offset() != elapsed_step_cycles {
                break;
            }

            apply_audio_mmio_write_event(machine, grouped_write_event)?;
            write_event_index += 1;
        }
    }

    let post_write_cycle_count = ending_cycle_offset
        .checked_sub(elapsed_step_cycles)
        .ok_or_else(|| DolrusError::new("gba machine audio MMIO replay post-write cycle count underflowed"))?;
    service_instruction_audio_mmio_replay_runtime_segment(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        post_write_cycle_count,
        step_collection,
    )
}

fn service_instruction_audio_mmio_replay_runtime_segment(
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

    let mut replay_segment_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(active_cycle_count);
    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
        Some(&mut replay_segment_quiet_window),
        None,
        Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::AudioMmioReplaySegment),
    )
}

fn first_audio_mmio_replay_write_event_index(
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    write_event_scratch: &[GbaMachineInstructionAudioMmioWriteEvent],
    starting_cycle_offset: u32,
    apply_events_at_starting_cycle_offset: bool,
) -> usize {
    for write_event_index in 0..audio_mmio_replay_plan.write_event_count() {
        let Some(write_event) = audio_mmio_replay_plan.write_event(write_event_scratch, write_event_index) else {
            break;
        };

        if apply_events_at_starting_cycle_offset {
            if write_event.cycle_offset() >= starting_cycle_offset {
                return write_event_index;
            }
        } else if write_event.cycle_offset() > starting_cycle_offset {
            return write_event_index;
        }
    }

    audio_mmio_replay_plan.write_event_count()
}

fn apply_audio_mmio_write_event(
    machine: &mut GbaMachine,
    write_event: GbaMachineInstructionAudioMmioWriteEvent,
) -> Result<(), DolrusError> {
    let register_bank = machine.memory_map.io_register_bank_mut()?;
    let result = match write_event.write_kind() {
        GbaMachineInstructionAudioMmioWriteKind::Byte { register_offset, value } => {
            machine
                .audio_controller
                .write_mmio_byte(register_bank, *register_offset, *value)
        }
        GbaMachineInstructionAudioMmioWriteKind::Halfword { register_offset, value } => {
            machine
                .audio_controller
                .write_mmio_halfword(register_bank, *register_offset, *value)
        }
        GbaMachineInstructionAudioMmioWriteKind::Word { register_offset, value } => {
            machine
                .audio_controller
                .write_mmio_word(register_bank, *register_offset, *value)
        }
    };
    machine.invalidate_runtime_audio_deadline();
    result
}

fn request_audio_dma_refills(
    machine: &mut GbaMachine,
    audio_step_outcome: crate::gba_machine_step_outcome::GbaMachineAudioStepOutcomeView<'_>,
    collect_dma_service_diagnostics: bool,
) -> Result<GbaMachineAudioDmaRequestSummary, DolrusError> {
    let audio_dma_bindings = machine.audio_dma_bindings;
    let audio_dma_request_outcome = {
        let dma_controller = &mut machine.dma_controller;
        let memory_map = &machine.memory_map;
        request_special_audio_dma_refills(dma_controller, memory_map, audio_dma_bindings, audio_step_outcome)?
    };
    let audio_dma_activation_count = audio_dma_request_outcome.activation_count();

    let dma_service_summary = if audio_dma_activation_count == 0 {
        GbaMachineDmaServiceSummary::default()
    } else {
        machine
            .service_all_pending_dma_transfers_with_trigger_summary_and_diagnostics(GbaMachineDmaServiceTrigger::AudioFifo, collect_dma_service_diagnostics)?
    };

    Ok(GbaMachineAudioDmaRequestSummary {
        activation_count: audio_dma_activation_count,
        dma_service_summary,
        first_post_trigger_cycle_count: audio_dma_request_outcome.first_activation_post_trigger_cycle_marker(),
    })
}

fn request_dma_timing(
    machine: &mut GbaMachine,
    timing: GbaDmaTransferTiming,
    trigger_count: u32,
    collect_dma_service_diagnostics: bool,
) -> Result<(u32, GbaMachineDmaServiceSummary), DolrusError> {
    if trigger_count == 0 {
        return Ok((0, GbaMachineDmaServiceSummary::default()));
    }

    let mut activation_count = 0;
    let mut dma_service_summary = GbaMachineDmaServiceSummary::default();
    let service_trigger = match timing {
        GbaDmaTransferTiming::HBlank => GbaMachineDmaServiceTrigger::HBlank,
        GbaDmaTransferTiming::VBlank => GbaMachineDmaServiceTrigger::VBlank,
        GbaDmaTransferTiming::Immediate | GbaDmaTransferTiming::Special => GbaMachineDmaServiceTrigger::ImmediatePending,
    };

    for _trigger_index in 0..trigger_count {
        let register_bank = machine.memory_map.io_register_bank()?;
        let activated_any_channel = machine.dma_controller.request_timing(register_bank, timing)?;

        if !activated_any_channel {
            continue;
        }

        activation_count += 1;
        dma_service_summary.accumulate_with_diagnostics(
            machine.service_all_pending_dma_transfers_with_trigger_summary_and_diagnostics(service_trigger, collect_dma_service_diagnostics)?,
            collect_dma_service_diagnostics,
        )?;
    }

    Ok((activation_count, dma_service_summary))
}

fn request_ppu_edge_dma_at_exact_boundary(
    machine: &mut GbaMachine,
    ppu_runtime_step_outcome: GbaMachinePpuRuntimeStepOutcome,
    remaining_cycles_after_boundary: u32,
    collect_dma_service_diagnostics: bool,
) -> Result<GbaMachinePpuDmaBoundarySummary, DolrusError> {
    let hblank_trigger_count = ppu_runtime_step_outcome.ppu_step_outcome.hblank_start_count();
    let mut first_hblank_post_edge_cycle_count = ppu_runtime_step_outcome.first_hblank_post_edge_cycle_count;
    if hblank_trigger_count != 0 {
        first_hblank_post_edge_cycle_count.set_max(remaining_cycles_after_boundary);
    }
    let (hblank_activation_count, hblank_dma_service_summary) = request_dma_timing_and_consume_post_trigger_cycles(
        machine,
        GbaDmaTransferTiming::HBlank,
        hblank_trigger_count,
        first_hblank_post_edge_cycle_count,
        collect_dma_service_diagnostics,
    )?;
    let vblank_trigger_count = ppu_runtime_step_outcome.ppu_step_outcome.vblank_entry_count();
    let mut first_vblank_post_edge_cycle_count = ppu_runtime_step_outcome.first_vblank_post_edge_cycle_count;
    if vblank_trigger_count != 0 {
        first_vblank_post_edge_cycle_count.set_max(remaining_cycles_after_boundary);
    }
    let (vblank_activation_count, vblank_dma_service_summary) = request_dma_timing_and_consume_post_trigger_cycles(
        machine,
        GbaDmaTransferTiming::VBlank,
        vblank_trigger_count,
        first_vblank_post_edge_cycle_count,
        collect_dma_service_diagnostics,
    )?;
    let mut dma_service_summary = GbaMachineDmaServiceSummary::default();
    dma_service_summary.accumulate_with_diagnostics(hblank_dma_service_summary, collect_dma_service_diagnostics)?;
    dma_service_summary.accumulate_with_diagnostics(vblank_dma_service_summary, collect_dma_service_diagnostics)?;

    Ok(GbaMachinePpuDmaBoundarySummary {
        dma_service_summary,
        hblank_activation_count,
        hblank_trigger_count,
        vblank_activation_count,
        vblank_trigger_count,
    })
}

fn step_ppu_and_capture_visible_frame(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
) -> Result<GbaMachinePpuRuntimeStepOutcome, DolrusError> {
    let mut remaining_cycles = elapsed_cycles;
    let mut total_step_outcome = GbaMachinePpuRuntimeStepOutcome::default();

    while remaining_cycles != 0 {
        let cycles_until_next_phase_edge = machine.ppu_controller.cycles_until_next_phase_edge();
        let ppu_step_cycles = remaining_cycles.min(cycles_until_next_phase_edge);
        let ppu_step_outcome = {
            let register_bank = machine.memory_map.io_register_bank_mut()?;
            if cycles_until_next_phase_edge == 0 {
                machine.ppu_controller.service_due_phase_edge(register_bank)?
            } else {
                machine.ppu_controller.step(register_bank, ppu_step_cycles)?
            }
        };

        if ppu_step_outcome.hblank_start_count() != 0 {
            machine.capture_current_visible_scanline()?;
        }
        if ppu_step_outcome.vblank_entry_count() != 0 {
            machine.latch_completed_visible_frame()?;
            let vblank_interrupt_will_not_reach_the_no_bios_irq_handler = machine.memory_map.with_io_register_bank(|register_bank| {
                let vblank_interrupt_mask = GbaInterruptKind::VBlank.bit_mask();
                Ok(register_bank.interrupt_enable() & vblank_interrupt_mask == 0 || register_bank.interrupt_request() & vblank_interrupt_mask == 0)
            })?;
            if vblank_interrupt_will_not_reach_the_no_bios_irq_handler {
                machine.complete_pending_no_bios_intr_wait_from_requested_interrupt(GbaInterruptKind::VBlank.bit_mask())?;
            }
        }
        if ppu_step_outcome.frame_start_count() != 0 {
            machine.clear_visible_frame();
        }

        if cycles_until_next_phase_edge != 0 {
            remaining_cycles -= ppu_step_cycles;
        }
        total_step_outcome.record_ppu_phase_step(ppu_step_outcome, remaining_cycles);
        consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed_by_ppu(machine, ppu_step_outcome, remaining_cycles)?;
    }

    Ok(total_step_outcome)
}

fn request_dma_timing_and_consume_post_trigger_cycles(
    machine: &mut GbaMachine,
    timing: GbaDmaTransferTiming,
    trigger_count: u32,
    first_post_trigger_cycle_count: ZeroIsNoneU32,
    collect_dma_service_diagnostics: bool,
) -> Result<(u32, GbaMachineDmaServiceSummary), DolrusError> {
    let (activation_count, dma_service_summary) = request_dma_timing(machine, timing, trigger_count, collect_dma_service_diagnostics)?;
    if activation_count != 0 {
        if let Some(first_post_trigger_cycle_count) = first_post_trigger_cycle_count.get() {
            consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, first_post_trigger_cycle_count)?;
        } else {
            synchronize_arm7tdmi_irq_entry_delay(machine)?;
        }
    }

    Ok((activation_count, dma_service_summary))
}

fn consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed_by_ppu(
    machine: &mut GbaMachine,
    ppu_step_outcome: GbaPpuStepOutcome,
    remaining_cycles_after_phase_edge: u32,
) -> Result<(), DolrusError> {
    if ppu_step_outcome.hblank_start_count() == 0 && ppu_step_outcome.vblank_entry_count() == 0 && ppu_step_outcome.vcounter_match_count() == 0 {
        return Ok(());
    }

    consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, remaining_cycles_after_phase_edge)
}

fn consume_exact_timer_overflow_cycles_if_irq_delay_was_newly_armed(
    machine: &mut GbaMachine,
    timer_step_chunk: GbaTimerStepChunk,
    remaining_cycles_after_boundary: u32,
) -> Result<[u32; GBA_TIMER_COUNT], DolrusError> {
    if !timer_step_chunk.any_overflowed() {
        return Ok([0; GBA_TIMER_COUNT]);
    }

    let handled_timer_overflow_counts = {
        let mut handled_timer_overflow_counts = [0; GBA_TIMER_COUNT];
        let interrupt_enable_mask = machine.memory_map.io_register_bank()?.interrupt_enable();
        let timer_overflow_cycle_counts = machine.runtime_scratch.runtime_timer_overflow_cycle_counts();
        for timer_id in GbaTimerId::ALL {
            if interrupt_enable_mask & timer_id.interrupt_kind().bit_mask() == 0 {
                continue;
            }
            let overflow_post_event_cycle_counts = timer_step_chunk.overflow_post_event_cycle_counts(timer_overflow_cycle_counts, timer_id);
            if !overflow_post_event_cycle_counts.is_empty() {
                handled_timer_overflow_counts[timer_id.index()] = overflow_post_event_cycle_counts.len() as u32;
            }
        }

        handled_timer_overflow_counts
    };
    if handled_timer_overflow_counts
        .iter()
        .all(|handled_timer_overflow_count| *handled_timer_overflow_count == 0)
    {
        return Ok([0; GBA_TIMER_COUNT]);
    }

    consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, remaining_cycles_after_boundary)?;
    Ok(handled_timer_overflow_counts)
}

fn consume_post_timer_overflow_cycles_if_irq_delay_was_newly_armed(
    machine: &mut GbaMachine,
    arm7tdmi_step_summary: &GbaMachineArm7tdmiStepSummary,
) -> Result<(), DolrusError> {
    let interrupt_enable_mask = machine.memory_map.io_register_bank()?.interrupt_enable();
    let mut first_post_overflow_cycle_count = ZeroIsNoneU32::none();
    for timer_id in GbaTimerId::ALL {
        if interrupt_enable_mask & timer_id.interrupt_kind().bit_mask() == 0 {
            continue;
        }

        if let Some(timer_post_overflow_cycle_count) = arm7tdmi_step_summary.first_timer_overflow_post_event_cycle_count(timer_id) {
            first_post_overflow_cycle_count.set_max(timer_post_overflow_cycle_count);
        }
    }

    if let Some(first_post_overflow_cycle_count) = first_post_overflow_cycle_count.get() {
        consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, first_post_overflow_cycle_count)?;
    }

    Ok(())
}

fn consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(
    machine: &mut GbaMachine,
    remaining_cycles_after_event: u32,
) -> Result<(), DolrusError> {
    // The CPU budget was already consumed for this coarse machine step, so late hardware IRQs need to
    // debit the cycles that elapsed after their own edge before the next `step()` begins.
    let irq_delay_was_inactive = machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_none();
    synchronize_arm7tdmi_irq_entry_delay(machine)?;
    if irq_delay_was_inactive && machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_some() {
        consume_arm7tdmi_irq_entry_delay_cycles(machine, remaining_cycles_after_event);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};
    use emulation_gba_audio::GbaAudioStereoSample;
    use emulation_gba_cartridge::GbaCartridgeHeader;
    use emulation_gba_dma::GbaDmaChannelId;
    use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
    use emulation_gba_io::{
        GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET,
        GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET,
        GBA_IO_REGISTER_WAITCNT_OFFSET,
    };
    use emulation_gba_serial::{GbaSerialStepOutcome, GbaSerialTransferRequest};
    use emulation_gba_timers::GbaTimerId;

    use super::super::{
        GbaMachine, arm7tdmi_decode_cache::DecodedHandlerKind, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState,
        dma_service::GbaMachineDmaServiceSummary,
    };
    use super::{
        GbaMachineArm7tdmiInstructionExecutionSource, GbaMachineLocalQuietWindowProof, GbaMachineRuntimeBoundary, GbaMachineRuntimeBoundaryAccumulator,
        GbaMachineRuntimeBoundaryReason, GbaMachineRuntimeBoundaryReasonSet, GbaMachineRuntimeDeadlineSource, batchable_instruction_runtime_quiet_window,
        consume_cycles_until_irq_entry_deadline_if_due, consume_machine_active_cycles, exact_eventless_runtime_boundary_is_due,
        instruction_audio_mmio_replay_is_allowed, instruction_source_can_carry_runtime_quiet_window,
        instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store, instruction_source_can_carry_runtime_quiet_window_with_safe_io_store,
        instruction_source_is_dma_quiet, instruction_source_is_runtime_prebatchable, low_power_wake_cycles_until_next_runtime_boundary,
        machine_local_runtime_quiet_window, next_eventless_runtime_boundary, next_scheduler_runtime_boundary,
        overrun_runtime_quiet_window_without_audio_replay, record_runtime_boundary_candidate, resolve_eventless_runtime_advance_cycle_count,
        runtime_boundary_candidate, service_exact_runtime_boundary_cycle, service_instruction_runtime_boundaries, service_overrun_runtime_step_cycles,
        service_runtime_step_cycles, service_runtime_step_cycles_with_proven_quiet_window, step_runtime_hardware_chunk, try_advance_runtime_eventlessly,
    };
    use crate::{
        GbaMachineArm7tdmiPerformanceHandlerKind, GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource, GbaMachineRuntimeBoundaryDiagnosticReason,
        gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep},
    };

    const AUDIO_CONTROL_HALFWORD_STORE_OPCODE: u32 = 0xE1C0_10B0;
    const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
    const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

    #[test]
    fn non_prebatchable_instruction_source_skips_runtime_quiet_window_query() {
        let mut machine = GbaMachine::new().unwrap();
        let mut cached_quiet_window = GbaMachineLocalQuietWindowProof::default();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();

        let skipped_quiet_window = batchable_instruction_runtime_quiet_window(&mut machine, 8, 0, &mut cached_quiet_window, false).unwrap();

        assert_eq!(skipped_quiet_window, None);
        assert_eq!(cached_quiet_window, GbaMachineLocalQuietWindowProof::default());
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_quiet_window_query_count(),
            0
        );

        cached_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(5);
        let carried_quiet_window = batchable_instruction_runtime_quiet_window(&mut machine, 8, 3, &mut cached_quiet_window, false).unwrap();

        assert_eq!(carried_quiet_window, Some(cached_quiet_window));
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_quiet_window_query_count(),
            0
        );

        let reused_quiet_window = batchable_instruction_runtime_quiet_window(&mut machine, 8, 0, &mut cached_quiet_window, true).unwrap();

        assert_eq!(reused_quiet_window, Some(GbaMachineLocalQuietWindowProof::capped_by_request(5)));
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_quiet_window_query_count(),
            0
        );

        cached_quiet_window = GbaMachineLocalQuietWindowProof::default();
        let queried_quiet_window = batchable_instruction_runtime_quiet_window(&mut machine, 8, 0, &mut cached_quiet_window, true).unwrap();

        assert!(queried_quiet_window.is_some());
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_quiet_window_query_count(),
            1
        );
    }

    #[test]
    fn branch_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let arm_branch_to_next_instruction = 0xEA00_0000;
        write_word(&mut machine, instruction_address, arm_branch_to_next_instruction);
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_load_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let thumb_halfword_load = 0x89D1;
        write_halfword(&mut machine, instruction_address, thumb_halfword_load);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_store_sources_do_not_carry_runtime_proofs() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let thumb_byte_store = 0x71D1;
        write_halfword(&mut machine, instruction_address, thumb_byte_store);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let store_address = 0x0200_2000;
        let thumb_word_store = 0x6001;
        write_halfword(&mut machine, instruction_address, thumb_word_store);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(0, store_address)?;
                register_file.write_register(1, 0x1234_5678)
            })
            .unwrap();

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_store_sources_keep_mmio_stores_on_generic_runtime_path() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let thumb_word_store = 0x6001;
        write_halfword(&mut machine, instruction_address, thumb_word_store);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(0, GBA_IO_START_ADDRESS)?;
                register_file.write_register(1, 0x1234_5678)
            })
            .unwrap();

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    }

    #[test]
    fn thumb_waitcnt_store_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
        let thumb_halfword_store = 0x8001;
        write_halfword(&mut machine, instruction_address, thumb_halfword_store);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(0, waitcnt_address)?;
                register_file.write_register(1, 0x0414)
            })
            .unwrap();

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
        assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_interrupt_store_sources_can_carry_runtime_proofs_when_they_leave_no_serviceable_irq() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let interrupt_enable_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET);
        let thumb_halfword_store = 0x8001;
        write_halfword(&mut machine, instruction_address, thumb_halfword_store);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(0, interrupt_enable_address)?;
                register_file.write_register(1, 0x0001)
            })
            .unwrap();

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_interrupt_store_sources_stay_generic_when_they_enable_a_pending_irq() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let interrupt_enable_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET);
        let thumb_halfword_store = 0x8001;
        write_halfword(&mut machine, instruction_address, thumb_halfword_store);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                request_interrupt(register_bank, GbaInterruptKind::VBlank);
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
            })
            .unwrap();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(0, interrupt_enable_address)?;
                register_file.write_register(1, GbaInterruptKind::VBlank.bit_mask().into())
            })
            .unwrap();

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    }

    #[test]
    fn arm_load_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let arm_word_load = 0xE590_1000;
        write_word(&mut machine, instruction_address, arm_word_load);
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn arm_store_sources_do_not_carry_runtime_proofs() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let arm_word_store = 0xE580_1000;
        write_word(&mut machine, instruction_address, arm_word_store);
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn arm_program_counter_load_sources_do_not_carry_runtime_proofs() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let arm_program_counter_load = 0xE590_F000;
        write_word(&mut machine, instruction_address, arm_program_counter_load);
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn arm_halfword_load_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let arm_halfword_load = 0xE1D0_10F0;
        write_word(&mut machine, instruction_address, arm_halfword_load);
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn arm_block_load_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let arm_load_multiple = 0xE890_0006;
        write_word(&mut machine, instruction_address, arm_load_multiple);
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn arm_block_store_sources_do_not_carry_runtime_proofs() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let arm_store_multiple = 0xE880_0006;
        write_word(&mut machine, instruction_address, arm_store_multiple);
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_block_load_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let thumb_pop_no_program_counter = 0xBC10;
        write_halfword(&mut machine, instruction_address, thumb_pop_no_program_counter);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_block_store_sources_do_not_carry_runtime_proofs() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let thumb_push_link_register = 0xB510;
        write_halfword(&mut machine, instruction_address, thumb_push_link_register);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_block_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let stack_pointer = 0x0200_2008;
        let thumb_push_link_register = 0xB510;
        write_halfword(&mut machine, instruction_address, thumb_push_link_register);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, stack_pointer))
            .unwrap();

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_block_store_sources_keep_mmio_stores_on_generic_runtime_path() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let stack_pointer = GBA_IO_START_ADDRESS + 8;
        let thumb_push_link_register = 0xB510;
        write_halfword(&mut machine, instruction_address, thumb_push_link_register);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, stack_pointer))
            .unwrap();

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    }

    #[test]
    fn thumb_block_program_counter_load_sources_do_not_carry_runtime_proofs() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let thumb_pop_program_counter = 0xBD00;
        write_halfword(&mut machine, instruction_address, thumb_pop_program_counter);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(!instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn thumb_register_control_transfer_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1000;
        let thumb_branch_exchange_link_register = 0x4770;
        write_halfword(&mut machine, instruction_address, thumb_branch_exchange_link_register);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

        let cached_decoded_instruction = machine
            .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
            .unwrap();
        let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

        assert!(instruction_source_can_carry_runtime_quiet_window(
            instruction_source,
            cached_decoded_instruction
        ));
        assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
        assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
    }

    #[test]
    fn irq_entry_deadline_cycle_consume_uses_scheduler_proof_without_requery() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        let mut available_cycles = 3;

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        consume_cycles_until_irq_entry_deadline_if_due(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            &mut available_cycles,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(available_cycles, 0);
        assert_eq!(arm7tdmi_step_summary.machine_active_cycle_count, 3);
        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(0));
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
        assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 1);
    }

    #[test]
    fn irq_entry_deadline_cycle_consume_requeries_when_live_boundary_intervenes() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        let mut available_cycles = 3;

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        consume_cycles_until_irq_entry_deadline_if_due(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            &mut available_cycles,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(available_cycles, 0);
        assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 1);
        assert_eq!(
            machine_step_outcome
                .runtime_boundary_diagnostics()
                .reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()],
            1
        );
    }

    #[test]
    fn overrun_quiet_window_rejects_earlier_irq_entry_deadline() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(1);

        let overrun_quiet_window = overrun_runtime_quiet_window_without_audio_replay(&mut machine, 2).unwrap();

        assert_eq!(overrun_quiet_window, None);
    }

    #[test]
    fn overrun_quiet_window_carries_eventful_boundaries_without_requery() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        service_overrun_runtime_step_cycles(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            2,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
        assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 1);
        assert_eq!(
            machine_step_outcome
                .runtime_boundary_diagnostics()
                .reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()],
            1
        );
    }

    #[test]
    fn one_cycle_instruction_runtime_boundary_reuses_proven_window_without_requery() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();
        let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, 1).unwrap();
        let instruction_step = test_instruction_step(1);
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        service_instruction_runtime_boundaries(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            &instruction_step,
            None,
            None,
            1,
            None,
            crate::GbaMachineStepCollection::Full,
            Some(&mut proven_quiet_window),
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
        assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 1);
        assert_eq!(performance_counters.exact_runtime_boundary_cycle_count(), 1);
        assert_eq!(
            machine_step_outcome
                .runtime_boundary_diagnostics()
                .reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()],
            1
        );
    }

    #[test]
    fn instruction_runtime_boundary_requeries_after_post_instruction_dma() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();
        let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, 1).unwrap();
        let instruction_step = test_instruction_step(1);
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        service_instruction_runtime_boundaries(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            &instruction_step,
            Some(DecodedHandlerKind::ThumbBranch),
            None,
            1,
            Some(GbaMachineDmaServiceSummary::new(1, true)),
            crate::GbaMachineStepCollection::Full,
            Some(&mut proven_quiet_window),
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
        assert_eq!(performance_counters.generic_runtime_flush_without_proof_count(), 1);
        assert_eq!(
            performance_counters.generic_runtime_flush_without_proof_handler_counts()[GbaMachineArm7tdmiPerformanceHandlerKind::ThumbBranch.index()],
            1
        );
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 1);
        assert_eq!(performance_counters.exact_runtime_boundary_cycle_count(), 1);
    }

    #[test]
    fn replay_gate_allows_replay_safe_post_instruction_dma_work() {
        let mut machine = build_sound1_restart_halfword_store_test_machine();
        let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

        assert!(instruction_audio_mmio_replay_is_allowed(
            &instruction_step,
            GbaMachineDmaServiceSummary::new(1, true),
        ));
    }

    #[test]
    fn replay_gate_blocks_replay_unsafe_post_instruction_dma_work() {
        let mut machine = build_sound1_restart_halfword_store_test_machine();
        let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

        assert!(!instruction_audio_mmio_replay_is_allowed(
            &instruction_step,
            GbaMachineDmaServiceSummary::new(1, false),
        ));
    }

    #[test]
    fn dma_service_can_skip_shape_diagnostics_while_counting_transfers() {
        let mut machine = build_sound1_restart_halfword_store_test_machine();
        let waitcnt_dma_source_address = 0x0200_1C10;
        let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);

        write_word(&mut machine, waitcnt_dma_source_address, 0x0000_0414);
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                machine
                    .dma_controller
                    .write_source_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_dma_source_address)?;
                machine
                    .dma_controller
                    .write_destination_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_address)?;
                machine
                    .dma_controller
                    .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma0, 1)?;
                machine
                    .dma_controller
                    .write_control(register_bank, GbaDmaChannelId::Dma0, 0x8000)
            })
            .unwrap();

        let dma_service_summary = machine
            .service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(false)
            .unwrap();

        assert_eq!(dma_service_summary.serviced_transfer_count(), 1);
        assert_eq!(dma_service_summary.diagnostics().transfer_count(), 0);
    }

    #[test]
    fn waitcnt_dma_writes_keep_instruction_audio_mmio_replay_timing_available() {
        let mut machine = build_sound1_restart_halfword_store_test_machine();
        let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
        let instruction_cycle_count = instruction_step.cycle_count();
        let waitcnt_dma_source_address = 0x0200_1C10;
        let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);

        write_word(&mut machine, waitcnt_dma_source_address, 0x0000_0414);
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                machine
                    .dma_controller
                    .write_source_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_dma_source_address)?;
                machine
                    .dma_controller
                    .write_destination_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_address)?;
                machine
                    .dma_controller
                    .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma0, 1)?;
                machine
                    .dma_controller
                    .write_control(register_bank, GbaDmaChannelId::Dma0, 0x8000)
            })
            .unwrap();

        let dma_service_summary = machine
            .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
            .unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        assert_eq!(dma_service_summary, GbaMachineDmaServiceSummary::new(1, true));
        let dma_service_diagnostics = dma_service_summary.diagnostics();
        assert_eq!(dma_service_diagnostics.transfer_count(), 1);
        assert_eq!(dma_service_diagnostics.completed_channel_transfer_count(), 1);
        assert_eq!(dma_service_diagnostics.audio_mmio_replay_unsafe_transfer_count(), 0);
        assert_eq!(
            dma_service_diagnostics.trigger_counts()[crate::GbaMachineDmaServiceTrigger::PostInstruction.index()],
            1
        );
        assert_eq!(
            dma_service_diagnostics.transfer_timing_counts()[emulation_gba_dma::GbaDmaTransferTiming::Immediate.index()],
            1
        );
        assert_eq!(dma_service_diagnostics.channel_counts()[GbaDmaChannelId::Dma0.index()], 1);
        assert_eq!(
            dma_service_diagnostics.transfer_width_counts()[emulation_gba_dma::GbaDmaTransferWidth::Halfword.index()],
            1
        );

        service_instruction_runtime_boundaries(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            &instruction_step,
            None,
            None,
            instruction_cycle_count,
            Some(dma_service_summary),
            crate::GbaMachineStepCollection::Full,
            None,
        )
        .unwrap();

        assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, instruction_cycle_count);
        machine
            .memory_map
            .with_io_register_bank(|register_bank| {
                assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET))?, 0x0414);
                assert_eq!(
                    machine
                        .audio_controller
                        .current_mixed_stereo_sample(register_bank)?,
                    GbaAudioStereoSample::default(),
                );
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn machine_step_advances_cartridge_rtc_from_elapsed_cycles() {
        let mut machine = GbaMachine::new().unwrap();
        let rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);

        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.step(GBA_RTC_SECOND_CYCLE_COUNT).unwrap();

        let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
        assert_eq!(cartridge_hardware_state.rtc_time_bytes(), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01]));
    }

    #[test]
    fn eventless_runtime_advance_steps_when_below_all_boundaries() {
        let mut machine = GbaMachine::new().unwrap();
        let starting_ppu_phase_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();

        assert!(try_advance_runtime_eventlessly(&mut machine, 1).unwrap());
        assert_eq!(machine.ppu_controller.cycles_until_next_phase_edge(), starting_ppu_phase_cycle_count - 1,);
    }

    #[test]
    fn eventless_runtime_advance_rejects_exact_audio_boundary() {
        let mut machine = GbaMachine::new().unwrap();
        let exact_audio_boundary_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
        let starting_ppu_phase_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();

        assert!(!try_advance_runtime_eventlessly(&mut machine, exact_audio_boundary_cycle_count).unwrap());
        assert_eq!(machine.ppu_controller.cycles_until_next_phase_edge(), starting_ppu_phase_cycle_count,);
    }

    #[test]
    fn eventless_runtime_advance_cycle_count_stops_before_the_earliest_boundary() {
        let mut machine = GbaMachine::new().unwrap();
        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

        assert_eq!(
            resolve_eventless_runtime_advance_cycle_count(&mut machine, next_boundary.cycle_count + 16).unwrap(),
            if next_boundary.cycle_count <= 1 {
                None
            } else {
                Some(next_boundary.cycle_count - 1)
            },
        );
    }

    #[test]
    fn fresh_eventful_runtime_boundary_does_not_record_live_reconciliation() {
        let mut machine = GbaMachine::new().unwrap();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();

        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap();

        assert!(next_boundary.is_some());
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_boundary_live_reconcile_count(),
            0
        );
    }

    #[test]
    fn eventless_runtime_advance_cycle_count_uses_positive_cached_boundary() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        machine.set_cached_eventful_runtime_boundary(Some((9, ppu_source_bitmask)));

        assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), Some(8));
        assert_eq!(machine.cached_eventful_runtime_boundary(), Some(Some((9, ppu_source_bitmask))));
    }

    #[test]
    fn eventless_runtime_advance_cycle_count_clamps_stale_cached_boundary_to_ppu_phase_edge() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        let ppu_advance_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge() - 5;
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_advance_cycle_count)
            .unwrap();
        machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));

        assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), Some(4));
    }

    #[test]
    fn next_eventless_runtime_boundary_clamps_stale_cached_boundary_to_live_ppu_phase_edge() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        let ppu_advance_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge() - 6;
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_advance_cycle_count)
            .unwrap();
        machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));

        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

        assert_eq!(next_boundary.cycle_count, 6);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
        );
        assert_eq!(machine.cached_eventful_runtime_boundary(), Some(Some((6, ppu_source_bitmask))));
    }

    #[test]
    fn stale_cached_eventful_runtime_boundary_records_live_reconciliation_source() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        let ppu_advance_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge() - 6;
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_advance_cycle_count)
            .unwrap();
        machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();

        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
        let performance_counters = machine.arm7tdmi_performance_counters();

        assert_eq!(next_boundary.cycle_count, 6);
        assert_eq!(performance_counters.runtime_boundary_live_reconcile_count(), 1);
        assert_eq!(
            performance_counters.runtime_boundary_live_reconcile_source_counts()[GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Ppu.index()],
            1
        );
    }

    #[test]
    fn eventless_runtime_advance_cycle_count_clamps_stale_cached_boundary_to_timer_overflow() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        machine
            .timer_controller
            .write_reload(GbaTimerId::Timer0, 0xFFFE);
        machine
            .timer_controller
            .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
            .unwrap();
        machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));

        assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), Some(1));
    }

    #[test]
    fn eventless_runtime_advance_cycle_count_publishes_due_cached_boundary() {
        let mut machine = GbaMachine::new().unwrap();
        let timer_source_bitmask = GbaMachineRuntimeDeadlineSource::Timer.bitmask();
        machine.set_cached_eventful_runtime_boundary(Some((0, timer_source_bitmask)));

        assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), None);
        assert_eq!(machine.cached_eventful_runtime_boundary(), Some(Some((0, timer_source_bitmask))));
        assert_eq!(machine.cached_non_low_power_scheduler_runtime_boundary(), Some(Some((0, timer_source_bitmask))));
    }

    #[test]
    fn exact_boundary_service_handles_live_timer_overflow_even_when_cached_reasons_omit_timer() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .timer_controller
            .write_reload(GbaTimerId::Timer0, 0xFFFF);
        machine
            .timer_controller
            .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
            .unwrap();
        let mut boundary_reasons = GbaMachineRuntimeBoundaryReasonSet::default();
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge);

        let exact_step = service_exact_runtime_boundary_cycle(&mut machine, boundary_reasons, 0, false).unwrap();

        assert_eq!(exact_step.timer_step_chunk.overflow_count(GbaTimerId::Timer0), 1);
    }

    #[test]
    fn exact_boundary_service_handles_live_ppu_edge_even_when_cached_reasons_omit_ppu() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();
        let mut boundary_reasons = GbaMachineRuntimeBoundaryReasonSet::default();
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::AudioSample);

        service_exact_runtime_boundary_cycle(&mut machine, boundary_reasons, 0, false).unwrap();
    }

    #[test]
    fn proven_quiet_window_rechecks_live_timer_boundary_before_eventless_advance() {
        let mut machine = GbaMachine::new().unwrap();
        let mut stale_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(10);
        machine
            .timer_controller
            .write_reload(GbaTimerId::Timer0, 0xFFFE);
        machine
            .timer_controller
            .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
            .unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        service_runtime_step_cycles_with_proven_quiet_window(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            2,
            crate::GbaMachineStepCollection::Full,
            Some(&mut stale_quiet_window),
        )
        .unwrap();

        assert_eq!(machine.timer_controller.cycles_until_next_eventless_boundary(), Some(2));
        assert_eq!(stale_quiet_window, GbaMachineLocalQuietWindowProof::default());
    }

    #[test]
    fn exact_eventless_runtime_boundary_uses_cached_boundary_state() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();

        machine.set_cached_eventful_runtime_boundary(Some((0, ppu_source_bitmask)));
        assert!(exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
        assert_eq!(machine.cached_eventful_runtime_boundary(), Some(Some((0, ppu_source_bitmask))));
        assert_eq!(machine.cached_non_low_power_scheduler_runtime_boundary(), Some(Some((0, ppu_source_bitmask))));

        machine.set_cached_eventful_runtime_boundary(Some((7, ppu_source_bitmask)));
        assert!(!exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
        assert_eq!(machine.cached_eventful_runtime_boundary(), Some(Some((7, ppu_source_bitmask))));

        machine.set_cached_eventful_runtime_boundary(None);
        assert!(!exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
        assert_eq!(machine.cached_eventful_runtime_boundary(), Some(None));
    }

    #[test]
    fn exact_eventless_runtime_boundary_publishes_live_due_ppu_when_cached_boundary_is_positive() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
            .unwrap();
        machine.set_cached_eventful_runtime_boundary(Some((7, ppu_source_bitmask)));

        assert!(exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
        assert_eq!(machine.cached_eventful_runtime_boundary(), Some(Some((0, ppu_source_bitmask))));
        assert_eq!(machine.cached_non_low_power_scheduler_runtime_boundary(), Some(Some((0, ppu_source_bitmask))));
    }

    #[test]
    fn runtime_hardware_chunk_preserves_unserviced_deadline_cache_entries() {
        let mut machine = GbaMachine::new().unwrap();
        let audio_boundary_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
        let ppu_boundary_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        assert!(audio_boundary_cycle_count < ppu_boundary_cycle_count);

        machine
            .refreshed_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu)
            .unwrap();
        machine
            .refreshed_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Audio)
            .unwrap();
        machine
            .refreshed_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Timer)
            .unwrap();

        let runtime_hardware_step = step_runtime_hardware_chunk(&mut machine, audio_boundary_cycle_count).unwrap();

        assert!(!runtime_hardware_step.audio_step_chunk.is_eventless());
        assert!(runtime_hardware_step.ppu_runtime_step_outcome.is_eventless());
        assert_eq!(
            machine
                .cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu)
                .unwrap(),
            Some(ppu_boundary_cycle_count - audio_boundary_cycle_count),
        );
    }

    #[test]
    fn runtime_boundary_service_preserves_active_cycle_accounting_at_exact_boundaries() {
        let mut machine = GbaMachine::new().unwrap();
        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        arm7tdmi_step_summary.machine_active_cycle_count = next_boundary.cycle_count;

        service_runtime_step_cycles(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            next_boundary.cycle_count,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();

        assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, next_boundary.cycle_count);
        runtime_boundary_accumulator
            .finalize(&mut arm7tdmi_step_summary, &mut machine_step_outcome)
            .unwrap();
    }

    #[test]
    fn runtime_boundary_diagnostics_record_eventless_advances_only_for_full_collection() {
        let mut full_machine = GbaMachine::new().unwrap();
        let mut runtime_essentials_machine = GbaMachine::new().unwrap();
        let mut full_outcome = crate::GbaMachineStepOutcome::default();
        let mut runtime_essentials_outcome = crate::GbaMachineStepOutcome::default();
        let mut full_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_essentials_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut full_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        let mut runtime_essentials_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        full_step_summary.machine_active_cycle_count = 1;
        runtime_essentials_step_summary.machine_active_cycle_count = 1;

        service_runtime_step_cycles(
            &mut full_machine,
            &mut full_outcome,
            &mut full_step_summary,
            &mut full_boundary_accumulator,
            1,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();
        service_runtime_step_cycles(
            &mut runtime_essentials_machine,
            &mut runtime_essentials_outcome,
            &mut runtime_essentials_step_summary,
            &mut runtime_essentials_boundary_accumulator,
            1,
            crate::GbaMachineStepCollection::RuntimeEssentials,
        )
        .unwrap();

        assert_eq!(
            full_outcome
                .runtime_boundary_diagnostics()
                .eventless_advance_count(),
            1
        );
        assert_eq!(
            runtime_essentials_outcome
                .runtime_boundary_diagnostics()
                .eventless_advance_count(),
            0
        );
    }

    #[test]
    fn runtime_service_matches_randomized_local_window_splits() {
        const TOTAL_RUNTIME_CYCLE_COUNT: u32 = 5_000;

        let whole_window_run = service_runtime_cycle_windows_for_test(&[TOTAL_RUNTIME_CYCLE_COUNT]);
        let split_window_run = service_runtime_cycle_windows_for_test(&deterministic_runtime_window_sequence(TOTAL_RUNTIME_CYCLE_COUNT));

        assert_eq!(split_window_run.step_summary, whole_window_run.step_summary);
        assert_eq!(
            split_window_run
                .machine
                .ppu_controller
                .cycles_until_next_phase_edge(),
            whole_window_run
                .machine
                .ppu_controller
                .cycles_until_next_phase_edge()
        );
        assert_eq!(
            split_window_run
                .machine
                .audio_controller
                .cycles_until_next_eventless_boundary(),
            whole_window_run
                .machine
                .audio_controller
                .cycles_until_next_eventless_boundary()
        );
        assert_eq!(
            split_window_run
                .machine
                .timer_controller
                .cycles_until_next_eventless_boundary(),
            whole_window_run
                .machine
                .timer_controller
                .cycles_until_next_eventless_boundary()
        );
    }

    #[test]
    fn runtime_boundary_diagnostics_record_exact_boundary_reasons() {
        let mut machine = GbaMachine::new().unwrap();
        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        arm7tdmi_step_summary.machine_active_cycle_count = next_boundary.cycle_count;

        service_runtime_step_cycles(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            next_boundary.cycle_count,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();

        let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
        assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
        assert_eq!(diagnostics.hardware_chunk_count(), 0);
        assert_eq!(diagnostics.eventless_advance_count(), 1);
        for boundary_reason in [
            GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
            GbaMachineRuntimeBoundaryReason::AudioSample,
            GbaMachineRuntimeBoundaryReason::TimerOverflow,
            GbaMachineRuntimeBoundaryReason::SerialTransfer,
            GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
            GbaMachineRuntimeBoundaryReason::LowPowerWake,
            GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite,
        ] {
            let diagnostic_reason = boundary_reason.diagnostic_reason();
            assert_eq!(
                diagnostics.reason_counts()[diagnostic_reason.index()] != 0,
                next_boundary.reasons.contains(boundary_reason),
                "unexpected diagnostic count for {}",
                diagnostic_reason.label(),
            );
        }
    }

    #[test]
    fn proven_quiet_window_services_exact_eventful_boundary_without_requery() {
        let mut machine = GbaMachine::new().unwrap();
        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
        let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, next_boundary.cycle_count).unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        arm7tdmi_step_summary.machine_active_cycle_count = next_boundary.cycle_count;

        assert_eq!(machine.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count(), 0);
        service_runtime_step_cycles_with_proven_quiet_window(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            next_boundary.cycle_count,
            crate::GbaMachineStepCollection::Full,
            Some(&mut proven_quiet_window),
        )
        .unwrap();

        assert_eq!(machine.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count(), 1);
        assert_eq!(proven_quiet_window.cycle_count(), 0);
        assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, next_boundary.cycle_count);
        let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
        assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
        assert_eq!(diagnostics.eventless_advance_count(), 1);
        runtime_boundary_accumulator
            .finalize(&mut arm7tdmi_step_summary, &mut machine_step_outcome)
            .unwrap();
    }

    #[test]
    fn proven_quiet_window_services_inner_eventful_boundary_without_requery_when_remainder_is_live_quiet() {
        let mut machine = GbaMachine::new().unwrap();
        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
        let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, next_boundary.cycle_count).unwrap();
        let active_cycle_count = next_boundary.cycle_count + 2;
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        arm7tdmi_step_summary.machine_active_cycle_count = active_cycle_count;

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        service_runtime_step_cycles_with_proven_quiet_window(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            active_cycle_count,
            crate::GbaMachineStepCollection::Full,
            Some(&mut proven_quiet_window),
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
        assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 1);
        assert_eq!(proven_quiet_window.cycle_count(), 0);
        assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, active_cycle_count);
        let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
        assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
        assert_eq!(diagnostics.eventless_advance_count(), 2);
    }

    #[test]
    fn proven_quiet_window_services_irq_entry_deadline_without_requery() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);
        let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, 3).unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        consume_machine_active_cycles(&mut machine, &mut arm7tdmi_step_summary, 3).unwrap();
        service_runtime_step_cycles_with_proven_quiet_window(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            3,
            crate::GbaMachineStepCollection::Full,
            Some(&mut proven_quiet_window),
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
        assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 1);
        assert_eq!(proven_quiet_window.cycle_count(), 0);
        assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, 3);
        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(0));
    }

    #[test]
    fn proven_quiet_window_keeps_low_power_wake_on_generic_path() {
        let mut machine = GbaMachine::new().unwrap();
        let mut proven_quiet_window =
            GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(3, GbaMachineRuntimeBoundaryReason::LowPowerWake));
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        service_runtime_step_cycles_with_proven_quiet_window(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            3,
            crate::GbaMachineStepCollection::Full,
            Some(&mut proven_quiet_window),
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
        assert_eq!(performance_counters.runtime_quiet_window_query_count(), 1);
    }

    #[test]
    fn proven_exact_eventful_quiet_window_rechecks_live_timer_boundary_before_prefix() {
        let mut machine = GbaMachine::new().unwrap();
        let mut proven_quiet_window =
            GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(3, GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
        machine
            .timer_controller
            .write_reload(GbaTimerId::Timer0, 0xFFFE);
        machine
            .timer_controller
            .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
            .unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        service_runtime_step_cycles_with_proven_quiet_window(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            3,
            crate::GbaMachineStepCollection::Full,
            Some(&mut proven_quiet_window),
        )
        .unwrap();

        let performance_counters = machine.arm7tdmi_performance_counters();
        assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 0);
        assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
        assert!(
            machine_step_outcome
                .runtime_boundary_diagnostics()
                .failed_eventless_advance_count()
                != 0
        );
    }

    struct RuntimeCycleWindowRun {
        machine: GbaMachine,
        step_summary: super::GbaMachineArm7tdmiStepSummary,
    }

    fn service_runtime_cycle_windows_for_test(runtime_cycle_windows: &[u32]) -> RuntimeCycleWindowRun {
        let total_runtime_cycle_count = runtime_cycle_windows.iter().copied().sum();
        let mut machine = GbaMachine::new().unwrap();
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut step_summary = super::GbaMachineArm7tdmiStepSummary {
            machine_active_cycle_count: total_runtime_cycle_count,
            ..Default::default()
        };
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

        for &runtime_cycle_window in runtime_cycle_windows {
            service_runtime_step_cycles(
                &mut machine,
                &mut machine_step_outcome,
                &mut step_summary,
                &mut runtime_boundary_accumulator,
                runtime_cycle_window,
                crate::GbaMachineStepCollection::RuntimeEssentials,
            )
            .unwrap();
        }

        runtime_boundary_accumulator
            .finalize(&mut step_summary, &mut machine_step_outcome)
            .unwrap();

        RuntimeCycleWindowRun { machine, step_summary }
    }

    fn deterministic_runtime_window_sequence(total_runtime_cycle_count: u32) -> Vec<u32> {
        let mut remaining_cycle_count = total_runtime_cycle_count;
        let mut runtime_cycle_windows = Vec::new();
        let mut random_state = 0xC0DE_5197u32;

        while remaining_cycle_count != 0 {
            random_state = random_state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let max_window_cycle_count = remaining_cycle_count.min(197);
            let runtime_cycle_window = (random_state % max_window_cycle_count).saturating_add(1);
            runtime_cycle_windows.push(runtime_cycle_window);
            remaining_cycle_count -= runtime_cycle_window;
        }

        runtime_cycle_windows
    }

    const fn test_instruction_step(cycle_count: u32) -> GbaMachineArm7tdmiInstructionStep {
        GbaMachineArm7tdmiInstructionStep::new(
            cycle_count,
            ArmExecutionMode::Arm,
            0x0800_0000,
            0,
            GbaMachineArm7tdmiInstructionExecutionOutcome::WiiUVirtualConsoleNoOp,
            None,
        )
    }

    #[test]
    fn one_cycle_runtime_boundaries_use_exact_service_instead_of_broad_hardware_chunks() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        assert!(ppu_phase_edge_cycle_count > 1);
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();

        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        arm7tdmi_step_summary.machine_active_cycle_count = 1;

        service_runtime_step_cycles(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            1,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();

        let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
        assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, 1);
        assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
        assert_eq!(diagnostics.hardware_chunk_count(), 0);
        assert_eq!(diagnostics.reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()], 1);
        assert_eq!(
            arm7tdmi_step_summary
                .ppu_runtime_step_outcome
                .ppu_step_outcome
                .hblank_start_count(),
            1
        );
    }

    #[test]
    fn due_now_runtime_boundaries_use_exact_service_instead_of_broad_hardware_chunks() {
        let mut machine = GbaMachine::new().unwrap();
        machine.set_cached_eventful_runtime_boundary(Some((0, GbaMachineRuntimeDeadlineSource::Ppu.bitmask())));
        let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
        let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
        let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
        arm7tdmi_step_summary.machine_active_cycle_count = 1;

        service_runtime_step_cycles(
            &mut machine,
            &mut machine_step_outcome,
            &mut arm7tdmi_step_summary,
            &mut runtime_boundary_accumulator,
            1,
            crate::GbaMachineStepCollection::Full,
        )
        .unwrap();

        let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
        assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, 1);
        assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
        assert_eq!(diagnostics.hardware_chunk_count(), 0);
        assert_eq!(diagnostics.reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()], 1);
    }

    #[test]
    fn exact_service_matches_broad_hardware_chunk_for_simultaneous_ppu_timer_boundary() {
        let mut exact_machine = build_timer0_overflow_irq_test_machine();
        let mut broad_machine = build_timer0_overflow_irq_test_machine();
        let ppu_phase_edge_cycle_count = exact_machine.ppu_controller.cycles_until_next_phase_edge();
        assert!(ppu_phase_edge_cycle_count > 1);
        exact_machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();
        broad_machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();

        let next_boundary = next_eventless_runtime_boundary(&mut exact_machine)
            .unwrap()
            .unwrap();
        assert_eq!(next_boundary.cycle_count, 1);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
        );
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::TimerOverflow)
        );
        let exact_step = service_exact_runtime_boundary_cycle(&mut exact_machine, next_boundary.reasons, 0, false).unwrap();
        let broad_step = step_runtime_hardware_chunk(&mut broad_machine, 1).unwrap();

        let mut exact_step_without_dma_accounting = exact_step;
        exact_step_without_dma_accounting.ppu_dma_boundary_summary = super::GbaMachinePpuDmaBoundarySummary::default();
        exact_step_without_dma_accounting.timer_overflow_irq_delay_handled_counts_at_exact_boundary = [0; super::GBA_TIMER_COUNT];
        assert_eq!(exact_step_without_dma_accounting, broad_step);
        assert_eq!(exact_step.ppu_dma_boundary_summary.hblank_trigger_count, 1);
        assert_eq!(read_timer0_count(&exact_machine), read_timer0_count(&broad_machine));
        assert_eq!(
            exact_machine.ppu_controller.cycles_until_next_phase_edge(),
            broad_machine.ppu_controller.cycles_until_next_phase_edge()
        );
        assert_eq!(
            exact_machine
                .memory_map
                .io_register_bank()
                .unwrap()
                .interrupt_request(),
            broad_machine
                .memory_map
                .io_register_bank()
                .unwrap()
                .interrupt_request(),
        );
    }

    #[test]
    fn exact_service_eventlessly_advances_active_serial_transfer_during_due_ppu_boundary_cycle() {
        let mut exact_machine = GbaMachine::new().unwrap();
        let mut broad_machine = GbaMachine::new().unwrap();
        exact_machine.write_serial_mode_control(0x0000).unwrap();
        broad_machine.write_serial_mode_control(0x0000).unwrap();
        exact_machine.activate_secondary_normal_transfer(64).unwrap();
        broad_machine.activate_secondary_normal_transfer(64).unwrap();
        let ppu_phase_edge_cycle_count = exact_machine.ppu_controller.cycles_until_next_phase_edge();
        assert!(ppu_phase_edge_cycle_count > 1);
        exact_machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
            .unwrap();
        broad_machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
            .unwrap();

        let next_boundary = next_eventless_runtime_boundary(&mut exact_machine)
            .unwrap()
            .unwrap();
        assert_eq!(next_boundary.cycle_count, 0);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
        );
        assert!(
            !next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::SerialTransfer)
        );
        let exact_step = service_exact_runtime_boundary_cycle(&mut exact_machine, next_boundary.reasons, 0, false).unwrap();
        let broad_step = step_runtime_hardware_chunk(&mut broad_machine, 1).unwrap();

        assert_eq!(exact_step.active_cycle_count, broad_step.active_cycle_count);
        assert_eq!(exact_step.timer_step_chunk, broad_step.timer_step_chunk);
        assert_eq!(exact_step.audio_step_chunk, broad_step.audio_step_chunk);
        assert_eq!(exact_step.ppu_runtime_step_outcome, broad_step.ppu_runtime_step_outcome);
        assert_eq!(exact_step.serial_step_outcome, GbaSerialStepOutcome::default());
        assert_eq!(exact_step.ppu_dma_boundary_summary.hblank_trigger_count, 1);
        assert_eq!(
            exact_machine.active_serial_transfer().unwrap(),
            Some(GbaSerialTransferRequest::Normal8 {
                send_data: 0,
                remaining_cycle_count: 63,
                total_cycle_count: 64,
            })
        );
        assert_eq!(exact_machine.active_serial_transfer().unwrap(), broad_machine.active_serial_transfer().unwrap());
    }

    #[test]
    fn due_ppu_boundary_services_hblank_dma_before_public_step_fallback() {
        let mut machine = GbaMachine::new().unwrap();
        write_halfword(&mut machine, 0x0200_0200, 0x1111);
        write_halfword(&mut machine, 0x0200_0202, 0x2222);
        configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0200, 0x0300_0200, 1, 0xA200);
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
            .unwrap();

        let mut step_outcome = crate::GbaMachineStepOutcome::default();
        machine
            .step_into_with_collection(1, &mut step_outcome, crate::GbaMachineStepCollection::Full)
            .unwrap();

        assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
        assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
        assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
        assert_eq!(read_halfword(&machine, 0x0300_0200), 0x1111);
        assert_eq!(read_halfword(&machine, 0x0300_0202), 0);
    }

    #[test]
    fn exact_timer_boundary_consumes_timer_irq_delay_with_remaining_cycles() {
        let mut machine = build_timer0_overflow_irq_test_machine();
        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

        assert_eq!(next_boundary.cycle_count, 1);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::TimerOverflow)
        );

        let exact_step = service_exact_runtime_boundary_cycle(&mut machine, next_boundary.reasons, 3, false).unwrap();

        assert_eq!(exact_step.timer_step_chunk.overflow_count(GbaTimerId::Timer0), 1);
        assert_eq!(
            exact_step.timer_overflow_irq_delay_handled_counts_at_exact_boundary[GbaTimerId::Timer0.index()],
            1
        );
        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    }

    #[test]
    fn runtime_essentials_keeps_timer_irq_timing_without_public_timer_chunks() {
        let mut full_machine = build_timer0_overflow_irq_test_machine();
        let mut runtime_essentials_machine = build_timer0_overflow_irq_test_machine();
        let mut full_outcome = crate::GbaMachineStepOutcome::default();
        let mut runtime_essentials_outcome = crate::GbaMachineStepOutcome::default();

        full_machine
            .step_into_with_collection(1, &mut full_outcome, crate::GbaMachineStepCollection::Full)
            .unwrap();
        runtime_essentials_machine
            .step_into_with_collection(1, &mut runtime_essentials_outcome, crate::GbaMachineStepCollection::RuntimeEssentials)
            .unwrap();

        assert_eq!(
            full_outcome
                .timer_step_outcome()
                .overflow_count(GbaTimerId::Timer0),
            1
        );
        assert_eq!(
            runtime_essentials_outcome
                .timer_step_outcome()
                .overflow_count(GbaTimerId::Timer0),
            0
        );
        assert_eq!(read_timer0_count(&runtime_essentials_machine), read_timer0_count(&full_machine));
        assert_eq!(
            runtime_essentials_machine
                .memory_map
                .io_register_bank()
                .unwrap()
                .interrupt_request(),
            full_machine
                .memory_map
                .io_register_bank()
                .unwrap()
                .interrupt_request()
        );
        assert_eq!(
            runtime_essentials_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
            full_machine.arm7tdmi_irq_entry_delay_remaining_cycles
        );
    }

    #[test]
    fn eventless_runtime_boundary_reports_the_earliest_default_boundary() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        let audio_boundary_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

        assert_eq!(next_boundary.cycle_count, ppu_phase_edge_cycle_count.min(audio_boundary_cycle_count));
        assert_eq!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge),
            ppu_phase_edge_cycle_count == next_boundary.cycle_count,
        );
        assert_eq!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::AudioSample),
            audio_boundary_cycle_count == next_boundary.cycle_count,
        );
    }

    #[test]
    fn local_quiet_window_reports_request_cap_without_a_near_boundary() {
        let mut machine = GbaMachine::new().unwrap();

        let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();

        assert_eq!(quiet_window.cycle_count(), 10);
        assert_eq!(quiet_window.stopping_reasons(), None);
    }

    #[test]
    fn local_quiet_window_reports_the_boundary_that_stops_the_proof() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        assert!(ppu_phase_edge_cycle_count > 1);
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
            .unwrap();

        let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();
        let stopping_reasons = quiet_window
            .stopping_reasons()
            .expect("expected the quiet-window proof to stop at a PPU boundary");

        assert_eq!(quiet_window.cycle_count(), 1);
        assert!(stopping_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
    }

    #[test]
    fn local_quiet_window_eventless_prefix_stops_before_eventful_boundary() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        assert!(ppu_phase_edge_cycle_count > 4);
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 4)
            .unwrap();

        let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();

        assert_eq!(quiet_window.cycle_count(), 4);
        assert_eq!(quiet_window.eventless_prefix_before_eventful_boundary(), Some(3));
    }

    #[test]
    fn local_quiet_window_clamps_stale_cached_scheduler_boundary_to_live_ppu_phase_edge() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        assert!(ppu_phase_edge_cycle_count > 6);
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 6)
            .unwrap();
        machine.set_cached_non_low_power_scheduler_runtime_boundary(Some((14, ppu_source_bitmask)));

        let quiet_window = machine_local_runtime_quiet_window(&mut machine, 14).unwrap();
        let stopping_reasons = quiet_window
            .stopping_reasons()
            .expect("expected stale scheduler cache to be clamped by the live PPU edge");

        assert_eq!(quiet_window.cycle_count(), 6);
        assert!(stopping_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
        assert_eq!(machine.cached_non_low_power_scheduler_runtime_boundary(), Some(Some((6, ppu_source_bitmask))));
    }

    #[test]
    fn local_quiet_window_eventless_prefix_rejects_scheduler_only_boundary() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

        let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();

        assert_eq!(quiet_window.cycle_count(), 3);
        assert_eq!(quiet_window.eventless_prefix_before_eventful_boundary(), None);
    }

    #[test]
    fn exact_eventless_runtime_guard_publishes_due_boundary_cache() {
        let mut machine = GbaMachine::new().unwrap();
        let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
            .unwrap();

        assert!(exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
        assert_eq!(
            machine.cached_eventful_runtime_boundary(),
            Some(Some((0, GbaMachineRuntimeDeadlineSource::Ppu.bitmask())))
        );
        assert_eq!(
            machine.cached_non_low_power_scheduler_runtime_boundary(),
            Some(Some((0, GbaMachineRuntimeDeadlineSource::Ppu.bitmask())))
        );

        let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
        assert_eq!(next_boundary.cycle_count, 0);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
        );
    }

    #[test]
    fn scheduler_runtime_boundary_surfaces_exact_irq_deadlines() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

        let next_boundary = next_scheduler_runtime_boundary(&mut machine).unwrap().unwrap();

        assert_eq!(next_boundary.cycle_count, 0);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::IrqEntryDeadline)
        );
    }

    #[test]
    fn scheduler_runtime_boundary_surfaces_positive_irq_deadlines() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(1);

        let next_boundary = next_scheduler_runtime_boundary(&mut machine).unwrap().unwrap();

        assert_eq!(next_boundary.cycle_count, 1);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::IrqEntryDeadline)
        );
    }

    #[test]
    fn low_power_wake_runtime_boundary_is_unarmed_without_a_pending_wake_source() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);

        assert_eq!(low_power_wake_cycles_until_next_runtime_boundary(&mut machine).unwrap(), None);
    }

    #[test]
    fn scheduler_runtime_boundary_surfaces_low_power_wake_edges() {
        let mut machine = GbaMachine::new().unwrap();
        machine.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VBlank.bit_mask())?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
                request_interrupt(register_bank, GbaInterruptKind::VBlank);
                Ok(())
            })
            .unwrap();

        let next_boundary = next_scheduler_runtime_boundary(&mut machine).unwrap().unwrap();

        assert_eq!(next_boundary.cycle_count, 0);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::LowPowerWake)
        );
    }

    #[test]
    fn runtime_boundary_candidate_merges_equal_cycle_reasons() {
        let mut next_boundary = Some(GbaMachineRuntimeBoundary::new(4, GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));

        record_runtime_boundary_candidate(
            &mut next_boundary,
            runtime_boundary_candidate(Some(4), GbaMachineRuntimeBoundaryReason::AudioSample),
        );

        let next_boundary = next_boundary.unwrap();
        assert_eq!(next_boundary.cycle_count, 4);
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
        );
        assert!(
            next_boundary
                .reasons
                .contains(GbaMachineRuntimeBoundaryReason::AudioSample)
        );
    }

    fn build_sound1_restart_halfword_store_test_machine() -> GbaMachine {
        let mut machine = GbaMachine::new().unwrap();
        let instruction_address = 0x0200_1C00;
        let sound1_restart_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET);
        let sound1_restart_control_value = 0x87FF;

        write_word(&mut machine, instruction_address, AUDIO_CONTROL_HALFWORD_STORE_OPCODE);
        machine
            .with_arm7tdmi_memory(|memory| {
                memory.store(
                    GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    0x0080,
                )?;
                memory.store(
                    GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    0x1070,
                )?;
                memory.store(
                    GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    0x0001,
                )?;
                memory.store(
                    GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET),
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    0xF0C0,
                )
            })
            .unwrap();
        initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(0, sound1_restart_control_address)?;
                register_file.write_register(1, sound1_restart_control_value)
            })
            .unwrap();

        machine
    }

    fn build_timer0_overflow_irq_test_machine() -> GbaMachine {
        let mut machine = GbaMachine::new().unwrap();

        machine
            .with_arm7tdmi_memory(|memory| {
                memory.store(
                    GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET),
                    Arm7tdmiMemoryAccessWidth::Word,
                    0x00C0_FFFF,
                )
            })
            .unwrap();
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
            })
            .unwrap();

        machine
    }

    fn read_timer0_count(machine: &GbaMachine) -> u16 {
        machine
            .memory_map
            .io_register_bank()
            .unwrap()
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap()
    }

    fn configure_dma_registers(
        machine: &mut GbaMachine,
        channel_id: GbaDmaChannelId,
        source_address: u32,
        destination_address: u32,
        transfer_unit_count: u16,
        control_value: u16,
    ) {
        let source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.source_register_offsets().0);
        let destination_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.destination_register_offsets().0);
        let count_and_control_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.transfer_unit_count_register_offset());
        let count_and_control_value = u32::from(transfer_unit_count) | (u32::from(control_value) << 16);

        machine
            .with_arm7tdmi_memory(|memory| {
                memory.store(source_register_address, Arm7tdmiMemoryAccessWidth::Word, source_address)?;
                memory.store(destination_register_address, Arm7tdmiMemoryAccessWidth::Word, destination_address)?;
                memory.store(count_and_control_register_address, Arm7tdmiMemoryAccessWidth::Word, count_and_control_value)
            })
            .unwrap();
    }

    fn initialize_arm7tdmi_instruction_execution(
        machine: &mut GbaMachine,
        instruction_address: u32,
    ) {
        machine.arm7tdmi_execution_enabled = true;
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
            .unwrap();
    }

    fn initialize_thumb_arm7tdmi_instruction_execution(
        machine: &mut GbaMachine,
        instruction_address: u32,
    ) {
        machine.arm7tdmi_execution_enabled = true;
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                let mut program_status_register = register_file.program_status_register();
                program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
                register_file.apply_cpsr(program_status_register)?;
                register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
            })
            .unwrap();
    }

    fn read_halfword(
        machine: &GbaMachine,
        address: u32,
    ) -> u16 {
        let byte_0 = machine.memory_map.read_u8(address).unwrap();
        let byte_1 = machine.memory_map.read_u8(address + 1).unwrap();
        u16::from_le_bytes([byte_0, byte_1])
    }

    fn write_halfword(
        machine: &mut GbaMachine,
        address: u32,
        value: u16,
    ) {
        let [byte_0, byte_1] = value.to_le_bytes();
        machine.memory_map.write_u8(address, byte_0).unwrap();
        machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    }

    fn write_word(
        machine: &mut GbaMachine,
        address: u32,
        value: u32,
    ) {
        let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
        machine.memory_map.write_u8(address, byte_0).unwrap();
        machine.memory_map.write_u8(address + 1, byte_1).unwrap();
        machine.memory_map.write_u8(address + 2, byte_2).unwrap();
        machine.memory_map.write_u8(address + 3, byte_3).unwrap();
    }

    fn build_test_rtc_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; rom_byte_count];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();
        rom_bytes[0x0100..0x0108].copy_from_slice(b"SIIRTC_V");

        rom_bytes
    }
}
