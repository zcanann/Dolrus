use emulation_gba_dma::GbaDmaChannelId;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDmaRegisterStoreTarget {
    Control,
    Setup,
}

pub(super) fn dma_halfword_store_target(store_address: u32) -> Option<(GbaDmaChannelId, GbaMachineArm7tdmiDmaRegisterStoreTarget)> {
    let register_offset = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())?;
    for channel_id in GbaDmaChannelId::ALL {
        if register_offset == channel_id.control_register_offset() {
            return Some((channel_id, GbaMachineArm7tdmiDmaRegisterStoreTarget::Control));
        }

        let (source_low_offset, source_high_offset) = channel_id.source_register_offsets();
        let (destination_low_offset, destination_high_offset) = channel_id.destination_register_offsets();
        if register_offset == source_low_offset
            || register_offset == source_high_offset
            || register_offset == destination_low_offset
            || register_offset == destination_high_offset
            || register_offset == channel_id.transfer_unit_count_register_offset()
        {
            return Some((channel_id, GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup));
        }
    }

    None
}

pub(super) fn dma_word_store_target(store_address: u32) -> Option<(GbaDmaChannelId, GbaMachineArm7tdmiDmaRegisterStoreTarget)> {
    let register_offset = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())?;
    for channel_id in GbaDmaChannelId::ALL {
        let (source_low_offset, _) = channel_id.source_register_offsets();
        if register_offset == source_low_offset {
            return Some((channel_id, GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup));
        }

        let (destination_low_offset, _) = channel_id.destination_register_offsets();
        if register_offset == destination_low_offset {
            return Some((channel_id, GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup));
        }

        if register_offset == channel_id.transfer_unit_count_register_offset() {
            return Some((channel_id, GbaMachineArm7tdmiDmaRegisterStoreTarget::Control));
        }
    }

    None
}
