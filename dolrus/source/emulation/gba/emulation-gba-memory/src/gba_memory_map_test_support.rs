use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_cartridge::GbaCartridgeHeader;

use crate::gba_detached_memory::GbaDetachedMemory;

pub(crate) fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();

    rom_bytes
}

pub(crate) fn build_test_cartridge_rom_with_save_signature(
    rom_byte_count: usize,
    save_signature: &[u8],
) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    rom_bytes[0x0100..0x0100 + save_signature.len()].copy_from_slice(save_signature);

    rom_bytes
}

pub(crate) fn build_test_cartridge_rom_with_rtc_signature(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"SIIRTC_V");

    rom_bytes
}

pub(crate) fn expected_open_bus_byte(local_address: u32) -> u8 {
    (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
}

pub(crate) fn write_dma_eeprom_block(
    memory: &mut dyn GbaDetachedMemory,
    block_index: u16,
    address_bit_count: u32,
    block_bytes: [u8; 8],
) -> Result<(), DolrusError> {
    let mut remaining_transfer_unit_count = 2 + address_bit_count + 64 + 1;

    write_dma_eeprom_bit(memory, 1, remaining_transfer_unit_count)?;
    remaining_transfer_unit_count -= 1;
    write_dma_eeprom_bit(memory, 0, remaining_transfer_unit_count)?;
    remaining_transfer_unit_count -= 1;

    for address_bit_index in (0..address_bit_count).rev() {
        let address_bit = (u32::from(block_index) >> address_bit_index) & 0x1;
        write_dma_eeprom_bit(memory, address_bit as u16, remaining_transfer_unit_count)?;
        remaining_transfer_unit_count -= 1;
    }

    for block_byte in block_bytes {
        for bit_index in (0..8).rev() {
            let data_bit = (block_byte >> bit_index) & 0x1;
            write_dma_eeprom_bit(memory, u16::from(data_bit), remaining_transfer_unit_count)?;
            remaining_transfer_unit_count -= 1;
        }
    }

    write_dma_eeprom_bit(memory, 0, remaining_transfer_unit_count)?;
    Ok(())
}

pub(crate) fn begin_dma_eeprom_read(
    memory: &mut dyn GbaDetachedMemory,
    block_index: u16,
    address_bit_count: u32,
) -> Result<(), DolrusError> {
    let mut remaining_transfer_unit_count = 2 + address_bit_count + 1;

    write_dma_eeprom_bit(memory, 1, remaining_transfer_unit_count)?;
    remaining_transfer_unit_count -= 1;
    write_dma_eeprom_bit(memory, 1, remaining_transfer_unit_count)?;
    remaining_transfer_unit_count -= 1;

    for address_bit_index in (0..address_bit_count).rev() {
        let address_bit = (u32::from(block_index) >> address_bit_index) & 0x1;
        write_dma_eeprom_bit(memory, address_bit as u16, remaining_transfer_unit_count)?;
        remaining_transfer_unit_count -= 1;
    }

    write_dma_eeprom_bit(memory, 0, remaining_transfer_unit_count)
}

pub(crate) fn read_dma_eeprom_block(memory: &mut dyn GbaDetachedMemory) -> Result<[u8; 8], DolrusError> {
    for _padding_bit_index in 0..4 {
        assert_eq!(memory.load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0000);
    }

    let mut block_bytes = [0; 8];
    for block_byte in &mut block_bytes {
        let mut assembled_byte = 0u8;
        for _bit_index in 0..8 {
            assembled_byte <<= 1;
            assembled_byte |= (memory.load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)? & 0x1) as u8;
        }

        *block_byte = assembled_byte;
    }

    Ok(block_bytes)
}

fn write_dma_eeprom_bit(
    memory: &mut dyn GbaDetachedMemory,
    bit: u16,
    remaining_transfer_unit_count: u32,
) -> Result<(), DolrusError> {
    memory.store_dma(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(bit), remaining_transfer_unit_count)
}
