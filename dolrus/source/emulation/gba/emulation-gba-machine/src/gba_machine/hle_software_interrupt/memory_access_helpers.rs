use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_memory::GbaMemoryMap;

use super::super::GbaMachine;

pub(super) fn checked_transfer_address(
    base_address: u32,
    byte_offset: u32,
    address_label: &str,
) -> Result<u32, DolrusError> {
    base_address
        .checked_add(byte_offset)
        .ok_or_else(|| DolrusError::new(format!("gba machine {address_label} overflowed during HLE software interrupt execution")))
}

pub(super) fn read_little_endian_halfword(
    memory_map: &GbaMemoryMap,
    address: u32,
) -> Result<u16, DolrusError> {
    let low_byte = u16::from(memory_map.read_u8(address)?);
    let high_byte = u16::from(memory_map.read_u8(checked_transfer_address(address, 1, "HLE halfword read")?)?);
    Ok(low_byte | (high_byte << 8))
}

pub(super) fn read_little_endian_word(
    memory_map: &GbaMemoryMap,
    address: u32,
) -> Result<u32, DolrusError> {
    let byte_0 = u32::from(memory_map.read_u8(address)?);
    let byte_1 = u32::from(memory_map.read_u8(checked_transfer_address(address, 1, "HLE word read")?)?);
    let byte_2 = u32::from(memory_map.read_u8(checked_transfer_address(address, 2, "HLE word read")?)?);
    let byte_3 = u32::from(memory_map.read_u8(checked_transfer_address(address, 3, "HLE word read")?)?);
    Ok(byte_0 | (byte_1 << 8) | (byte_2 << 16) | (byte_3 << 24))
}

pub(super) fn store_signed_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: i16,
) -> Result<(), DolrusError> {
    machine.store_hle_value(address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value as u16))
}

pub(super) fn store_signed_word(
    machine: &mut GbaMachine,
    address: u32,
    value: i32,
) -> Result<(), DolrusError> {
    machine.store_hle_value(address, Arm7tdmiMemoryAccessWidth::Word, value as u32)
}

pub(super) fn bit_unpack_mask(width: u32) -> Result<u32, DolrusError> {
    match width {
        1 => Ok(0x01),
        2 => Ok(0x03),
        4 => Ok(0x0F),
        8 => Ok(0xFF),
        16 => Ok(0xFFFF),
        32 => Ok(u32::MAX),
        _ => Err(DolrusError::new(format!("gba machine BitUnPack width {width} is unsupported"))),
    }
}

pub(super) fn read_decompressed_byte(
    memory_map: &GbaMemoryMap,
    address: u32,
    destination_access_width: Arm7tdmiMemoryAccessWidth,
) -> Result<u8, DolrusError> {
    if destination_access_width == Arm7tdmiMemoryAccessWidth::Byte {
        return memory_map.read_u8(address);
    }

    let stored_halfword = u32::from(read_little_endian_halfword(memory_map, address & !0x1)?);
    Ok(if address & 0x1 == 0 {
        stored_halfword as u8
    } else {
        (stored_halfword >> 8) as u8
    })
}

pub(super) fn write_decompressed_byte(
    machine: &mut GbaMachine,
    address: u32,
    destination_access_width: Arm7tdmiMemoryAccessWidth,
    byte_value: u8,
    pending_halfword_low_byte: &mut Option<u8>,
) -> Result<(), DolrusError> {
    if destination_access_width == Arm7tdmiMemoryAccessWidth::Byte {
        return machine.write_hle_byte(address, byte_value);
    }

    if address & 0x1 == 0 {
        *pending_halfword_low_byte = Some(byte_value);
        return Ok(());
    }

    let halfword_value = u16::from(pending_halfword_low_byte.take().unwrap_or(0)) | (u16::from(byte_value) << 8);
    machine.store_hle_value(address & !0x1, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(halfword_value))
}
