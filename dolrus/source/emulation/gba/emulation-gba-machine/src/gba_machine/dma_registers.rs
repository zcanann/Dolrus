use common_errors::DolrusError;
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaAddressControl, GbaDmaChannelId, GbaDmaControl, GbaDmaTransferTiming, GbaDmaTransferWidth};
use emulation_gba_io::GbaIoRegisterBank;

use super::GbaMachine;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;

impl GbaMachine {
    pub fn write_dma_control(
        &mut self,
        channel_id: GbaDmaChannelId,
        control_value: u16,
    ) -> Result<(), DolrusError> {
        let dma_controller = &mut self.dma_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| dma_controller.write_control(register_bank, channel_id, control_value))?;
        self.refresh_audio_dma_binding(channel_id)
    }

    pub fn write_dma_destination_address(
        &mut self,
        channel_id: GbaDmaChannelId,
        destination_address: u32,
    ) -> Result<u32, DolrusError> {
        let dma_controller = &mut self.dma_controller;
        let masked_destination_address = self
            .memory_map
            .with_io_register_bank_mut(|register_bank| dma_controller.write_destination_address(register_bank, channel_id, destination_address))?;
        self.refresh_audio_dma_binding(channel_id)?;
        Ok(masked_destination_address)
    }

    pub fn write_dma_source_address(
        &mut self,
        channel_id: GbaDmaChannelId,
        source_address: u32,
    ) -> Result<u32, DolrusError> {
        let dma_controller = &mut self.dma_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| dma_controller.write_source_address(register_bank, channel_id, source_address))
    }

    pub fn write_dma_transfer_unit_count(
        &mut self,
        channel_id: GbaDmaChannelId,
        transfer_unit_count: u16,
    ) -> Result<u32, DolrusError> {
        let dma_controller = &mut self.dma_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| dma_controller.write_transfer_unit_count(register_bank, channel_id, transfer_unit_count))
    }

    fn refresh_audio_dma_binding(
        &mut self,
        channel_id: GbaDmaChannelId,
    ) -> Result<(), DolrusError> {
        let audio_dma_target = read_audio_dma_target(self, channel_id)?;

        for binding in &mut self.audio_dma_bindings {
            if *binding == Some(channel_id) {
                *binding = None;
            }
        }

        if let Some(audio_channel_id) = audio_dma_target {
            self.audio_dma_bindings[audio_channel_id.index()] = Some(channel_id);
        }

        Ok(())
    }
}

fn read_audio_dma_target(
    machine: &GbaMachine,
    channel_id: GbaDmaChannelId,
) -> Result<Option<GbaAudioDirectSoundChannelId>, DolrusError> {
    if !channel_id.supports_timing(GbaDmaTransferTiming::Special) {
        return Ok(None);
    }

    machine.memory_map.with_io_register_bank(|register_bank| {
        let control = read_dma_control(register_bank, channel_id)?;
        if !control.enabled()
            || control.timing() != GbaDmaTransferTiming::Special
            || control.destination_address_control() != GbaDmaAddressControl::Fixed
            || control.transfer_width() != GbaDmaTransferWidth::Word
        {
            return Ok(None);
        }

        let aligned_destination_address = control
            .transfer_width()
            .align_address(read_dma_destination_address(register_bank, channel_id)?);
        Ok(audio_fifo_channel_id(aligned_destination_address))
    })
}

fn audio_fifo_channel_id(destination_address: u32) -> Option<GbaAudioDirectSoundChannelId> {
    GbaAudioDirectSoundChannelId::ALL
        .iter()
        .copied()
        .find(|channel_id| fifo_destination_address(*channel_id) == destination_address)
}

fn fifo_destination_address(channel_id: GbaAudioDirectSoundChannelId) -> u32 {
    let (fifo_lower_register_offset, _) = channel_id.fifo_register_offsets();
    GBA_IO_START_ADDRESS + u32::from(fifo_lower_register_offset)
}

fn read_dma_control(
    register_bank: &GbaIoRegisterBank,
    channel_id: GbaDmaChannelId,
) -> Result<GbaDmaControl, DolrusError> {
    let control_value = register_bank.read_halfword(u32::from(channel_id.control_register_offset()))?;
    Ok(GbaDmaControl::new(control_value).masked_for_channel(channel_id))
}

fn read_dma_destination_address(
    register_bank: &GbaIoRegisterBank,
    channel_id: GbaDmaChannelId,
) -> Result<u32, DolrusError> {
    let (lower_register_offset, upper_register_offset) = channel_id.destination_register_offsets();
    Ok(u32::from(register_bank.read_halfword(u32::from(lower_register_offset))?)
        | (u32::from(register_bank.read_halfword(u32::from(upper_register_offset))?) << 16))
}
