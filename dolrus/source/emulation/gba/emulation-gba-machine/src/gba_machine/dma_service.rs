use common_errors::DolrusError;
use emulation_gba_dma::GbaDmaTransferStepOutcome;

use super::GbaMachine;

impl GbaMachine {
    pub fn service_next_dma_transfer(&mut self) -> Result<Option<GbaDmaTransferStepOutcome>, DolrusError> {
        let dma_controller = &mut self.dma_controller;

        self.memory_map
            .with_io_register_bank_and_non_io_memory_mut(|register_bank, memory| dma_controller.service_next_active_transfer(register_bank, memory))
    }
}
