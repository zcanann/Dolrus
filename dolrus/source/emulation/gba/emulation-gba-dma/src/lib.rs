mod gba_dma_activation_options;
mod gba_dma_address_control;
mod gba_dma_channel_id;
mod gba_dma_control;
mod gba_dma_controller;
mod gba_dma_prepared_transfer;
mod gba_dma_transfer_step_outcome;
mod gba_dma_transfer_timing;
mod gba_dma_transfer_width;

#[cfg(test)]
mod gba_dma_controller_tests;

pub use gba_dma_activation_options::GbaDmaActivationOptions;
pub use gba_dma_address_control::GbaDmaAddressControl;
pub(crate) use gba_dma_channel_id::GBA_DMA_CHANNEL_COUNT;
pub use gba_dma_channel_id::GbaDmaChannelId;
pub use gba_dma_control::GbaDmaControl;
pub use gba_dma_controller::GbaDmaController;
pub use gba_dma_prepared_transfer::GbaDmaPreparedTransfer;
pub use gba_dma_transfer_step_outcome::GbaDmaTransferStepOutcome;
pub use gba_dma_transfer_timing::GbaDmaTransferTiming;
pub use gba_dma_transfer_width::GbaDmaTransferWidth;
