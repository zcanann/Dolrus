use common_errors::DolrusError;
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_audio::GbaAudioTimerStepOutcome;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController};
use emulation_gba_memory::GbaMemoryMap;

const GBA_AUDIO_FIFO_DMA_TRANSFER_UNIT_COUNT: u32 = 4;

pub(super) fn request_audio_dma_refills(
    dma_controller: &mut GbaDmaController,
    memory_map: &GbaMemoryMap,
    audio_dma_bindings: [Option<GbaDmaChannelId>; 2],
    audio_step_outcome: &GbaAudioTimerStepOutcome,
) -> Result<u32, DolrusError> {
    if !audio_step_outcome.any_dma_refill_requested() {
        return Ok(0);
    }

    memory_map.with_io_register_bank(|register_bank| {
        let mut activation_count = 0;

        for audio_channel_id in GbaAudioDirectSoundChannelId::ALL {
            if !audio_step_outcome
                .direct_sound_summary(audio_channel_id)
                .dma_refill_requested()
            {
                continue;
            }

            let Some(bound_dma_channel_id) = audio_dma_bindings[audio_channel_id.index()] else {
                continue;
            };

            if dma_controller.request_special_with_transfer_unit_count(register_bank, bound_dma_channel_id, GBA_AUDIO_FIFO_DMA_TRANSFER_UNIT_COUNT)? {
                activation_count += 1;
            }
        }

        Ok(activation_count)
    })
}
