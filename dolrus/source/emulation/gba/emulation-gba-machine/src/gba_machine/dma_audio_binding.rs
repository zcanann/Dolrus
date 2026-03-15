use common_errors::DolrusError;
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaControl, GbaDmaTransferTiming};
use emulation_gba_io::GbaIoRegisterBank;

pub(super) fn refresh_audio_dma_binding_for_channel(
    register_bank: &GbaIoRegisterBank,
    audio_dma_bindings: &mut [Option<GbaDmaChannelId>; 2],
    channel_id: GbaDmaChannelId,
) -> Result<(), DolrusError> {
    clear_channel_binding(audio_dma_bindings, channel_id);

    if !matches!(channel_id, GbaDmaChannelId::Dma1 | GbaDmaChannelId::Dma2) {
        return Ok(());
    }

    let control = GbaDmaControl::new(register_bank.read_halfword(u32::from(channel_id.control_register_offset()))?).masked_for_channel(channel_id);
    if !control.enabled() || control.timing() != GbaDmaTransferTiming::Special {
        return Ok(());
    }

    let (destination_lower_register_offset, destination_upper_register_offset) = channel_id.destination_register_offsets();
    let destination_address = read_register_word(register_bank, destination_lower_register_offset, destination_upper_register_offset)?;
    let Some(audio_channel_id) = audio_fifo_channel_id(destination_address) else {
        return Ok(());
    };

    audio_dma_bindings[audio_channel_id.index()] = Some(channel_id);
    Ok(())
}

fn audio_fifo_channel_id(destination_address: u32) -> Option<GbaAudioDirectSoundChannelId> {
    GbaAudioDirectSoundChannelId::ALL
        .iter()
        .copied()
        .find(|audio_channel_id| fifo_destination_address(*audio_channel_id) == destination_address)
}

fn clear_channel_binding(
    audio_dma_bindings: &mut [Option<GbaDmaChannelId>; 2],
    channel_id: GbaDmaChannelId,
) {
    for binding in audio_dma_bindings {
        if *binding == Some(channel_id) {
            *binding = None;
        }
    }
}

fn fifo_destination_address(audio_channel_id: GbaAudioDirectSoundChannelId) -> u32 {
    let (fifo_lower_register_offset, _) = audio_channel_id.fifo_register_offsets();
    0x0400_0000 + u32::from(fifo_lower_register_offset)
}

fn read_register_word(
    register_bank: &GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
) -> Result<u32, DolrusError> {
    let lower_halfword = register_bank.read_halfword(u32::from(lower_register_offset))?;
    let upper_halfword = register_bank.read_halfword(u32::from(upper_register_offset))?;

    Ok(u32::from(lower_halfword) | (u32::from(upper_halfword) << 16))
}
