use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_audio::{GbaAudioController, GbaAudioDirectSoundChannelId};
use emulation_gba_io::{GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_FIFO_B_LO_OFFSET, GbaIoRegisterBank};
use emulation_gba_memory::GbaDetachedMemory;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_03FF;
const GBA_IO_FIFO_A_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_FIFO_A_LO_OFFSET as u32;
const GBA_IO_FIFO_B_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_FIFO_B_LO_OFFSET as u32;

pub(super) fn store_dma_destination<Memory>(
    audio_controller: &mut GbaAudioController,
    register_bank: &mut GbaIoRegisterBank,
    memory: &mut Memory,
    destination_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    transferred_value: u32,
    remaining_transfer_unit_count: u32,
) -> Result<(), DolrusError>
where
    Memory: GbaDetachedMemory + ?Sized,
{
    if !is_io_address(destination_address) {
        return memory.store_dma(destination_address, access_width, transferred_value, remaining_transfer_unit_count);
    }

    let Some(channel_id) = fifo_channel_id(destination_address, access_width) else {
        return Err(unsupported_detached_io_error(destination_address));
    };

    audio_controller.write_fifo_word(register_bank, channel_id, transferred_value)?;
    Ok(())
}

fn fifo_channel_id(
    destination_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> Option<GbaAudioDirectSoundChannelId> {
    if access_width != Arm7tdmiMemoryAccessWidth::Word {
        return None;
    }

    match access_width.aligned_address(destination_address) {
        GBA_IO_FIFO_A_ADDRESS => Some(GbaAudioDirectSoundChannelId::ChannelA),
        GBA_IO_FIFO_B_ADDRESS => Some(GbaAudioDirectSoundChannelId::ChannelB),
        _ => None,
    }
}

fn is_io_address(address: u32) -> bool {
    (GBA_IO_START_ADDRESS..=GBA_IO_END_ADDRESS).contains(&address)
}

fn unsupported_detached_io_error(destination_address: u32) -> DolrusError {
    DolrusError::new(format!(
        "gba machine DMA cannot write detached IO address 0x{destination_address:08X}; only Direct Sound FIFO word stores are currently supported"
    ))
}
