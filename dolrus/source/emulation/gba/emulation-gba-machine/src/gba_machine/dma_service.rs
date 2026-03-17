use common_errors::DolrusError;
use emulation_gba_dma::GbaDmaTransferStepOutcome;

use super::{
    GbaMachine,
    dma_destination_store::{apply_staged_dma_mmio_writes, store_dma_destination},
};

impl GbaMachine {
    pub(crate) fn service_next_dma_transfer(&mut self) -> Result<Option<GbaDmaTransferStepOutcome>, DolrusError> {
        let dma_controller = &mut self.dma_controller;
        let audio_dma_bindings = &mut self.audio_dma_bindings;
        let audio_controller = &mut self.audio_controller;
        let input_controller = &mut self.input_controller;
        let ppu_controller = &mut self.ppu_controller;
        let serial_controller = &mut self.serial_controller;
        let timer_controller = &mut self.timer_controller;
        let arm7tdmi_irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;

        self.memory_map
            .with_io_register_bank_and_non_io_memory_mut(|register_bank, memory| {
                let prepared_transfer = match dma_controller.prepare_next_active_transfer(register_bank, memory)? {
                    Some(prepared_transfer) => prepared_transfer,
                    None => return Ok(None),
                };
                let staged_dma_mmio_writes = store_dma_destination(
                    audio_controller,
                    input_controller,
                    ppu_controller,
                    serial_controller,
                    timer_controller,
                    arm7tdmi_irq_entry_delay_remaining_cycles,
                    register_bank,
                    memory,
                    prepared_transfer.destination_address(),
                    prepared_transfer.transfer_width().access_width(),
                    prepared_transfer.transferred_value(),
                    prepared_transfer.remaining_transfer_unit_count(),
                )?;
                let transfer_outcome = dma_controller.commit_prepared_transfer(register_bank, prepared_transfer)?;
                apply_staged_dma_mmio_writes(dma_controller, audio_dma_bindings, register_bank, staged_dma_mmio_writes)?;
                Ok(Some(transfer_outcome))
            })
    }

    pub(super) fn service_all_pending_dma_transfers(&mut self) -> Result<u32, DolrusError> {
        let mut serviced_dma_transfer_count = 0;

        while self.service_next_dma_transfer()?.is_some() {
            serviced_dma_transfer_count += 1;
        }

        Ok(serviced_dma_transfer_count)
    }
}
