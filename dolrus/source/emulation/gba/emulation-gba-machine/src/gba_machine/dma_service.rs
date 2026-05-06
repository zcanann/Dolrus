use common_errors::DolrusError;
use emulation_gba_dma::GbaDmaTransferStepOutcome;

use super::{
    GbaMachine,
    dma_destination_store::{apply_staged_dma_mmio_writes, store_dma_destination},
    dma_source_memory::GbaMachineDmaSourceMemory,
};
use crate::{GbaMachineDmaServiceDiagnostics, GbaMachineDmaServiceTrigger};

#[derive(Clone, Debug, Eq, PartialEq)]
struct GbaMachineDmaTransferServiceOutcome {
    audio_mmio_timed_replay_safe: bool,
    transfer_outcome: GbaDmaTransferStepOutcome,
}

impl GbaMachineDmaTransferServiceOutcome {
    const fn new(
        transfer_outcome: GbaDmaTransferStepOutcome,
        audio_mmio_timed_replay_safe: bool,
    ) -> Self {
        Self {
            audio_mmio_timed_replay_safe,
            transfer_outcome,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct GbaMachineDmaServiceSummary {
    audio_mmio_timed_replay_safe: bool,
    diagnostics: GbaMachineDmaServiceDiagnostics,
    serviced_transfer_count: u32,
}

impl PartialEq for GbaMachineDmaServiceSummary {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.audio_mmio_timed_replay_safe == other.audio_mmio_timed_replay_safe && self.serviced_transfer_count == other.serviced_transfer_count
    }
}

impl Eq for GbaMachineDmaServiceSummary {}

impl Default for GbaMachineDmaServiceSummary {
    fn default() -> Self {
        Self {
            audio_mmio_timed_replay_safe: true,
            diagnostics: GbaMachineDmaServiceDiagnostics::default(),
            serviced_transfer_count: 0,
        }
    }
}

impl GbaMachineDmaServiceSummary {
    #[cfg(test)]
    pub(super) fn new(
        serviced_transfer_count: u32,
        audio_mmio_timed_replay_safe: bool,
    ) -> Self {
        Self {
            audio_mmio_timed_replay_safe,
            diagnostics: GbaMachineDmaServiceDiagnostics::default(),
            serviced_transfer_count,
        }
    }

    pub(super) const fn audio_mmio_timed_replay_safe(self) -> bool {
        self.audio_mmio_timed_replay_safe
    }

    pub(super) const fn serviced_transfer_count(self) -> u32 {
        self.serviced_transfer_count
    }

    pub(super) const fn matches_idle_summary(self) -> bool {
        self.audio_mmio_timed_replay_safe && self.serviced_transfer_count == 0
    }

    pub(super) const fn diagnostics(self) -> GbaMachineDmaServiceDiagnostics {
        self.diagnostics
    }

    fn record_transfer(
        &mut self,
        trigger: GbaMachineDmaServiceTrigger,
        transfer_outcome: &GbaDmaTransferStepOutcome,
        transfer_audio_mmio_timed_replay_safe: bool,
        collect_diagnostics: bool,
    ) -> Result<(), DolrusError> {
        self.serviced_transfer_count = self
            .serviced_transfer_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine DMA serviced transfer count overflowed"))?;
        if !transfer_audio_mmio_timed_replay_safe {
            self.audio_mmio_timed_replay_safe = false;
        }
        if collect_diagnostics {
            self.diagnostics
                .record_transfer(trigger, transfer_outcome, transfer_audio_mmio_timed_replay_safe);
        }

        Ok(())
    }

    pub(super) fn accumulate_with_diagnostics(
        &mut self,
        other: Self,
        collect_diagnostics: bool,
    ) -> Result<(), DolrusError> {
        self.serviced_transfer_count = self
            .serviced_transfer_count
            .checked_add(other.serviced_transfer_count)
            .ok_or_else(|| DolrusError::new("gba machine DMA serviced transfer count overflowed"))?;
        self.audio_mmio_timed_replay_safe &= other.audio_mmio_timed_replay_safe;
        if collect_diagnostics {
            self.diagnostics.accumulate(other.diagnostics);
        }
        Ok(())
    }
}

impl GbaMachine {
    #[cfg(test)]
    pub(crate) fn service_next_dma_transfer(&mut self) -> Result<Option<GbaDmaTransferStepOutcome>, DolrusError> {
        Ok(self
            .service_next_dma_transfer_with_summary()?
            .map(|service_outcome| service_outcome.transfer_outcome))
    }

    fn service_next_dma_transfer_with_summary(&mut self) -> Result<Option<GbaMachineDmaTransferServiceOutcome>, DolrusError> {
        let dma_controller = &mut self.dma_controller;
        let audio_dma_bindings = &mut self.audio_dma_bindings;
        let audio_controller = &mut self.audio_controller;
        let input_controller = &mut self.input_controller;
        let ppu_controller = &mut self.ppu_controller;
        let serial_controller = &mut self.serial_controller;
        let timer_controller = &mut self.timer_controller;
        let runtime_deadline_cache = &mut self.runtime_deadline_cache;
        let arm7tdmi_irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles = &mut self.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles = &mut self.pending_game_pak_irq_entry_delay_cycles;
        let arm7tdmi_low_power_state = &mut self.arm7tdmi_low_power_state;
        let arm7tdmi_active_block_cursor = &mut self.arm7tdmi_active_block_cursor;
        let arm7tdmi_block_store = &mut self.arm7tdmi_block_store;
        let arm7tdmi_decode_cache = &mut self.arm7tdmi_decode_cache;
        let arm7tdmi_execution_diagnostics = &mut self.arm7tdmi_execution_diagnostics;

        self.memory_map
            .with_io_register_bank_and_non_io_memory_mut(|register_bank, memory| {
                let prepared_transfer = {
                    let mut source_memory = GbaMachineDmaSourceMemory::new(register_bank, memory);
                    dma_controller.prepare_next_active_transfer(register_bank, &mut source_memory)?
                };
                let prepared_transfer = match prepared_transfer {
                    Some(prepared_transfer) => prepared_transfer,
                    None => return Ok(None),
                };
                let destination_store_outcome = store_dma_destination(
                    audio_controller,
                    input_controller,
                    ppu_controller,
                    serial_controller,
                    timer_controller,
                    runtime_deadline_cache,
                    arm7tdmi_irq_entry_delay_remaining_cycles,
                    active_game_pak_irq_entry_delay_cycles,
                    pending_game_pak_irq_entry_delay_cycles,
                    arm7tdmi_low_power_state,
                    register_bank,
                    memory,
                    prepared_transfer.destination_address(),
                    prepared_transfer.transfer_width().access_width(),
                    prepared_transfer.transferred_value(),
                    prepared_transfer.remaining_transfer_unit_count(),
                )?;
                *arm7tdmi_active_block_cursor = Default::default();
                arm7tdmi_block_store.invalidate_work_ram_write(prepared_transfer.destination_address(), prepared_transfer.transfer_width().access_width());
                arm7tdmi_decode_cache.invalidate_work_ram_write(prepared_transfer.destination_address(), prepared_transfer.transfer_width().access_width());
                arm7tdmi_execution_diagnostics.record_dma_work_ram_write(
                    prepared_transfer.channel_id(),
                    prepared_transfer.source_address(),
                    prepared_transfer.transfer_width().access_width(),
                    prepared_transfer.destination_address(),
                    prepared_transfer.transferred_value(),
                    prepared_transfer.remaining_transfer_unit_count(),
                );
                let transfer_outcome = dma_controller.commit_prepared_transfer(register_bank, prepared_transfer)?;
                let audio_mmio_timed_replay_safe = destination_store_outcome.audio_mmio_timed_replay_safe();
                apply_staged_dma_mmio_writes(
                    dma_controller,
                    audio_dma_bindings,
                    register_bank,
                    destination_store_outcome.into_staged_dma_mmio_writes(),
                )?;
                Ok(Some(GbaMachineDmaTransferServiceOutcome::new(transfer_outcome, audio_mmio_timed_replay_safe)))
            })
    }

    #[cfg(test)]
    pub(super) fn service_all_pending_dma_transfers_with_audio_mmio_replay_summary(&mut self) -> Result<GbaMachineDmaServiceSummary, DolrusError> {
        self.service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(true)
    }

    pub(super) fn service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(
        &mut self,
        collect_diagnostics: bool,
    ) -> Result<GbaMachineDmaServiceSummary, DolrusError> {
        self.service_all_pending_dma_transfers_with_trigger_summary_and_diagnostics(GbaMachineDmaServiceTrigger::PostInstruction, collect_diagnostics)
    }

    pub(super) fn service_all_pending_dma_transfers_with_trigger_summary_and_diagnostics(
        &mut self,
        trigger: GbaMachineDmaServiceTrigger,
        collect_diagnostics: bool,
    ) -> Result<GbaMachineDmaServiceSummary, DolrusError> {
        if self.dma_controller.pending_channel().is_none() {
            return Ok(GbaMachineDmaServiceSummary::default());
        }

        let mut service_summary = GbaMachineDmaServiceSummary::default();

        while let Some(service_outcome) = self.service_next_dma_transfer_with_summary()? {
            service_summary.record_transfer(
                trigger,
                &service_outcome.transfer_outcome,
                service_outcome.audio_mmio_timed_replay_safe,
                collect_diagnostics,
            )?;
        }

        Ok(service_summary)
    }
}
