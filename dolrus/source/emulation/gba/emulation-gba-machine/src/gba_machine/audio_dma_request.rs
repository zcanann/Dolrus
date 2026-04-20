use common_errors::DolrusError;
use common_types::ZeroIsNoneU32;
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_audio::GbaAudioTimerStepOutcome;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaController, GbaDmaTransferWidth};
use emulation_gba_memory::GbaMemoryMap;

const GBA_AUDIO_FIFO_DMA_ACTIVATION_OPTIONS: GbaDmaActivationOptions = GbaDmaActivationOptions::new()
    .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
    .with_transfer_unit_count_override(4)
    .with_transfer_width_override(GbaDmaTransferWidth::Word);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaAudioDmaRefillRequestOutcome {
    activation_count: u32,
    first_activation_post_trigger_cycle_count: ZeroIsNoneU32,
}

impl GbaAudioDmaRefillRequestOutcome {
    pub(super) const fn activation_count(self) -> u32 {
        self.activation_count
    }

    pub(super) const fn first_activation_post_trigger_cycle_count(self) -> Option<u32> {
        self.first_activation_post_trigger_cycle_count.get()
    }
}

pub(super) fn request_audio_dma_refills(
    dma_controller: &mut GbaDmaController,
    memory_map: &GbaMemoryMap,
    audio_dma_bindings: [Option<GbaDmaChannelId>; 2],
    audio_step_outcome: &GbaAudioTimerStepOutcome,
) -> Result<GbaAudioDmaRefillRequestOutcome, DolrusError> {
    if !audio_step_outcome.any_dma_refill_requested() {
        return Ok(GbaAudioDmaRefillRequestOutcome::default());
    }

    memory_map.with_io_register_bank(|register_bank| {
        let mut request_outcome = GbaAudioDmaRefillRequestOutcome::default();

        for audio_channel_id in GbaAudioDirectSoundChannelId::ALL {
            let direct_sound_summary = audio_step_outcome.direct_sound_summary(audio_channel_id);
            if !direct_sound_summary.dma_refill_requested() {
                continue;
            }

            let Some(bound_dma_channel_id) = audio_dma_bindings[audio_channel_id.index()] else {
                continue;
            };

            if dma_controller.request_special_with_options(register_bank, bound_dma_channel_id, GBA_AUDIO_FIFO_DMA_ACTIVATION_OPTIONS)? {
                request_outcome.activation_count += 1;
                if let Some(first_dma_refill_post_trigger_cycle_count) = direct_sound_summary.first_dma_refill_post_trigger_cycle_count() {
                    let updated_first_activation_post_trigger_cycle_count = request_outcome
                        .first_activation_post_trigger_cycle_count
                        .get()
                        .map(|recorded_cycle_count| recorded_cycle_count.max(first_dma_refill_post_trigger_cycle_count))
                        .unwrap_or(first_dma_refill_post_trigger_cycle_count);
                    request_outcome
                        .first_activation_post_trigger_cycle_count
                        .set(updated_first_activation_post_trigger_cycle_count);
                }
            }
        }

        Ok(request_outcome)
    })
}
