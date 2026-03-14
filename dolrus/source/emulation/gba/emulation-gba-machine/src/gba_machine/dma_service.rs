use common_errors::DolrusError;
use emulation_gba_dma::GbaDmaTransferStepOutcome;

use super::{GbaMachine, dma_destination_store::store_dma_destination};

impl GbaMachine {
    pub fn service_next_dma_transfer(&mut self) -> Result<Option<GbaDmaTransferStepOutcome>, DolrusError> {
        let dma_controller = &mut self.dma_controller;
        let audio_controller = &mut self.audio_controller;

        self.memory_map
            .with_io_register_bank_and_non_io_memory_mut(|register_bank, memory| {
                dma_controller.service_next_active_transfer_with_destination_store(
                    register_bank,
                    memory,
                    |register_bank, memory, destination_address, access_width, transferred_value| {
                        store_dma_destination(audio_controller, register_bank, memory, destination_address, access_width, transferred_value)
                    },
                )
            })
    }
}
