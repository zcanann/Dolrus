use common_errors::DolrusError;
use emulation_gba_dma::GbaDmaTransferStepOutcome;

use super::{GbaMachine, dma_destination_store::store_dma_destination};

impl GbaMachine {
    pub(crate) fn service_next_dma_transfer(&mut self) -> Result<Option<GbaDmaTransferStepOutcome>, DolrusError> {
        let dma_controller = &mut self.dma_controller;
        let audio_controller = &mut self.audio_controller;
        let input_controller = &mut self.input_controller;
        let ppu_controller = &mut self.ppu_controller;
        let serial_controller = &mut self.serial_controller;
        let timer_controller = &mut self.timer_controller;
        let arm7tdmi_irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;

        self.memory_map
            .with_io_register_bank_and_non_io_memory_mut(|register_bank, memory| {
                dma_controller.service_next_active_transfer_with_destination_store(
                    register_bank,
                    memory,
                    |register_bank, memory, destination_address, access_width, transferred_value, remaining_transfer_unit_count| {
                        store_dma_destination(
                            audio_controller,
                            input_controller,
                            ppu_controller,
                            serial_controller,
                            timer_controller,
                            arm7tdmi_irq_entry_delay_remaining_cycles,
                            register_bank,
                            memory,
                            destination_address,
                            access_width,
                            transferred_value,
                            remaining_transfer_unit_count,
                        )
                    },
                )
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
