use common_errors::DolrusError;
use emulation_gba_io::GbaIoRegisterBank;

use crate::GbaDmaChannelId;

use super::GbaDmaController;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaDmaMmioRegisterKind {
    Control,
    DestinationAddress,
    SourceAddress,
    TransferUnitCount,
}

impl GbaDmaController {
    pub fn write_mmio_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<(), DolrusError> {
        let (channel_id, register_kind) = dma_register_kind(register_offset).ok_or_else(|| {
            DolrusError::new(format!(
                "GBA DMA MMIO register offset 0x{register_offset:04X} is not owned by the DMA controller"
            ))
        })?;

        match register_kind {
            GbaDmaMmioRegisterKind::SourceAddress => {
                let next_source_address =
                    compose_dma_register_word_after_halfword_write(register_bank, channel_id.source_register_offsets(), register_offset, value)?;
                self.write_source_address(register_bank, channel_id, next_source_address)
                    .map(|_| ())
            }
            GbaDmaMmioRegisterKind::DestinationAddress => {
                let next_destination_address =
                    compose_dma_register_word_after_halfword_write(register_bank, channel_id.destination_register_offsets(), register_offset, value)?;
                self.write_destination_address(register_bank, channel_id, next_destination_address)
                    .map(|_| ())
            }
            GbaDmaMmioRegisterKind::TransferUnitCount => self
                .write_transfer_unit_count(register_bank, channel_id, value)
                .map(|_| ()),
            GbaDmaMmioRegisterKind::Control => self.write_control(register_bank, channel_id, value),
        }
    }
}

fn compose_dma_register_word_after_halfword_write(
    register_bank: &GbaIoRegisterBank,
    register_offsets: (u16, u16),
    written_register_offset: u16,
    written_value: u16,
) -> Result<u32, DolrusError> {
    let (lower_register_offset, upper_register_offset) = register_offsets;
    let current_word = read_register_word(register_bank, lower_register_offset, upper_register_offset)?;

    match written_register_offset {
        offset if offset == lower_register_offset => Ok((current_word & 0xFFFF_0000) | u32::from(written_value)),
        offset if offset == upper_register_offset => Ok((current_word & 0x0000_FFFF) | (u32::from(written_value) << 16)),
        _ => Err(DolrusError::new(format!(
            "GBA DMA register pair 0x{lower_register_offset:04X}/0x{upper_register_offset:04X} does not contain halfword offset 0x{written_register_offset:04X}"
        ))),
    }
}

fn dma_register_kind(register_offset: u16) -> Option<(GbaDmaChannelId, GbaDmaMmioRegisterKind)> {
    GbaDmaChannelId::ALL.iter().copied().find_map(|channel_id| {
        let (source_lower_register_offset, source_upper_register_offset) = channel_id.source_register_offsets();
        if matches!(register_offset, offset if offset == source_lower_register_offset || offset == source_upper_register_offset) {
            return Some((channel_id, GbaDmaMmioRegisterKind::SourceAddress));
        }

        let (destination_lower_register_offset, destination_upper_register_offset) = channel_id.destination_register_offsets();
        if matches!(
            register_offset,
            offset if offset == destination_lower_register_offset || offset == destination_upper_register_offset
        ) {
            return Some((channel_id, GbaDmaMmioRegisterKind::DestinationAddress));
        }

        if register_offset == channel_id.transfer_unit_count_register_offset() {
            Some((channel_id, GbaDmaMmioRegisterKind::TransferUnitCount))
        } else if register_offset == channel_id.control_register_offset() {
            Some((channel_id, GbaDmaMmioRegisterKind::Control))
        } else {
            None
        }
    })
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
