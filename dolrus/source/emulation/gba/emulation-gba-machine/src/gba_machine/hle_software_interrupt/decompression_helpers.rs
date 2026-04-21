use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_io::GbaIoRegisterBank;
use emulation_gba_memory::GbaMemoryMap;

use super::{
    super::GbaMachine,
    memory_access_helpers::{
        bit_unpack_mask, checked_transfer_address, read_decompressed_byte, read_little_endian_halfword, read_little_endian_word, write_decompressed_byte,
    },
};
use crate::gba_machine::arm7tdmi_timing::{GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, access_cycle_count_for_register_bank};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const GBA_HUFFMAN_NODE_OFFSET_MASK: u8 = 0x3F;
const GBA_HUFFMAN_NODE_RIGHT_TERMINAL_FLAG: u8 = 0x40;
const GBA_HUFFMAN_NODE_LEFT_TERMINAL_FLAG: u8 = 0x80;

impl GbaMachine {
    pub(super) fn estimate_lz77_uncomp_extra_cycle_count(
        &self,
        source_address: u32,
        destination_address: u32,
        destination_access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        self.memory_map.with_io_register_bank(|register_bank| {
            estimate_lz77_uncomp_extra_cycle_count_for_state(&self.memory_map, register_bank, source_address, destination_address, destination_access_width)
        })
    }

    pub(super) fn apply_huff_uncomp(
        &mut self,
        source_address: u32,
        destination_address: u32,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address & !0x3;
        let mut destination_address = destination_address;
        let header = read_little_endian_word(&self.memory_map, source_address)?;
        let mut remaining_byte_count = header >> 8;
        validate_huffman_output_byte_count(remaining_byte_count)?;
        let data_bit_width = normalized_huffman_data_bit_width(header & 0xF)?;
        let encoded_tree_size = u32::from(
            self.memory_map
                .read_u8(checked_transfer_address(source_address, 4, "Huff source")?)?,
        );
        let tree_byte_count = encoded_tree_size
            .checked_mul(2)
            .and_then(|tree_size| tree_size.checked_add(1))
            .ok_or_else(|| DolrusError::new("gba machine Huff tree size overflowed"))?;
        let tree_base_address = checked_transfer_address(source_address, 5, "Huff tree")?;
        source_address = checked_transfer_address(tree_base_address, tree_byte_count, "Huff source")?;
        let root_node = self.memory_map.read_u8(tree_base_address)?;
        let mut node_address = tree_base_address;
        let mut node = root_node;
        let mut packed_output_word = 0u32;
        let mut used_output_bit_count = 0u32;
        let data_bit_mask = bit_unpack_mask(data_bit_width)?;

        while remaining_byte_count != 0 {
            let mut bitstream = read_little_endian_word(&self.memory_map, source_address)?;
            source_address = checked_transfer_address(source_address, 4, "Huff source")?;
            let mut remaining_bitstream_bit_count = 32u32;

            while remaining_bitstream_bit_count != 0 && remaining_byte_count != 0 {
                let child_pair_base_address = checked_huffman_child_pair_base_address(node_address, node)?;
                let decoded_value = if bitstream & 0x8000_0000 != 0 {
                    if huffman_node_right_is_terminal(node) {
                        u32::from(
                            self.memory_map
                                .read_u8(checked_transfer_address(child_pair_base_address, 1, "Huff tree")?)?,
                        )
                    } else {
                        node_address = checked_transfer_address(child_pair_base_address, 1, "Huff tree")?;
                        node = self.memory_map.read_u8(node_address)?;
                        bitstream <<= 1;
                        remaining_bitstream_bit_count -= 1;
                        continue;
                    }
                } else if huffman_node_left_is_terminal(node) {
                    u32::from(self.memory_map.read_u8(child_pair_base_address)?)
                } else {
                    node_address = child_pair_base_address;
                    node = self.memory_map.read_u8(node_address)?;
                    bitstream <<= 1;
                    remaining_bitstream_bit_count -= 1;
                    continue;
                };

                packed_output_word |= (decoded_value & data_bit_mask) << used_output_bit_count;
                used_output_bit_count += data_bit_width;
                node_address = tree_base_address;
                node = root_node;

                if used_output_bit_count == 32 {
                    self.store_hle_value(destination_address, Arm7tdmiMemoryAccessWidth::Word, packed_output_word)?;
                    destination_address = checked_transfer_address(destination_address, 4, "Huff destination")?;
                    packed_output_word = 0;
                    used_output_bit_count = 0;
                    remaining_byte_count = remaining_byte_count
                        .checked_sub(4)
                        .ok_or_else(|| DolrusError::new("gba machine Huff remaining byte count underflowed"))?;
                }

                bitstream <<= 1;
                remaining_bitstream_bit_count -= 1;
            }
        }

        self.arm7tdmi_register_file.write_register(0, source_address)?;
        self.arm7tdmi_register_file
            .write_register(1, destination_address)
    }

    pub(super) fn apply_diff_unfilter(
        &mut self,
        source_address: u32,
        destination_address: u32,
        input_access_width: Arm7tdmiMemoryAccessWidth,
        output_access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address & !0x3;
        let mut destination_address = destination_address;
        let header = read_little_endian_word(&self.memory_map, source_address)?;
        let mut remaining_byte_count = header >> 8;
        let mut packed_halfword = 0u16;
        let mut previous_value = 0u16;
        source_address = checked_transfer_address(source_address, 4, "DiffUnFilter source")?;

        while remaining_byte_count != 0 {
            let diff_value = match input_access_width {
                Arm7tdmiMemoryAccessWidth::Byte => u16::from(self.memory_map.read_u8(source_address)?),
                Arm7tdmiMemoryAccessWidth::Halfword => read_little_endian_halfword(&self.memory_map, source_address)?,
                unsupported_access_width => {
                    return Err(DolrusError::new(format!(
                        "gba machine DiffUnFilter input access width {:?} is unsupported",
                        unsupported_access_width
                    )));
                }
            };
            let next_value = previous_value.wrapping_add(diff_value);

            if output_access_width == Arm7tdmiMemoryAccessWidth::Halfword && input_access_width == Arm7tdmiMemoryAccessWidth::Byte {
                packed_halfword >>= 8;
                packed_halfword |= next_value << 8;
                if source_address & 0x1 != 0 {
                    self.store_hle_value(destination_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(packed_halfword))?;
                    destination_address = checked_transfer_address(destination_address, output_access_width.byte_count(), "DiffUnFilter destination")?;
                    remaining_byte_count = remaining_byte_count
                        .checked_sub(output_access_width.byte_count())
                        .ok_or_else(|| DolrusError::new("gba machine DiffUnFilter remaining byte count underflowed"))?;
                }
            } else if output_access_width == Arm7tdmiMemoryAccessWidth::Byte {
                self.write_hle_byte(destination_address, next_value as u8)?;
                destination_address = checked_transfer_address(destination_address, output_access_width.byte_count(), "DiffUnFilter destination")?;
                remaining_byte_count = remaining_byte_count
                    .checked_sub(output_access_width.byte_count())
                    .ok_or_else(|| DolrusError::new("gba machine DiffUnFilter remaining byte count underflowed"))?;
            } else if output_access_width == Arm7tdmiMemoryAccessWidth::Halfword {
                self.store_hle_value(destination_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(next_value))?;
                destination_address = checked_transfer_address(destination_address, output_access_width.byte_count(), "DiffUnFilter destination")?;
                remaining_byte_count = remaining_byte_count
                    .checked_sub(output_access_width.byte_count())
                    .ok_or_else(|| DolrusError::new("gba machine DiffUnFilter remaining byte count underflowed"))?;
            } else {
                return Err(DolrusError::new(format!(
                    "gba machine DiffUnFilter output access width {:?} is unsupported",
                    output_access_width
                )));
            }

            previous_value = next_value;
            source_address = checked_transfer_address(source_address, input_access_width.byte_count(), "DiffUnFilter source")?;
        }

        self.arm7tdmi_register_file.write_register(0, source_address)?;
        self.arm7tdmi_register_file
            .write_register(1, destination_address)
    }

    pub(super) fn apply_lz77_uncomp(
        &mut self,
        source_address: u32,
        destination_address: u32,
        destination_access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address;
        let mut destination_address = destination_address;
        let header = read_little_endian_word(&self.memory_map, source_address)?;
        let mut remaining_byte_count = header >> 8;
        source_address = checked_transfer_address(source_address, 4, "Lz77 source")?;
        let mut block_header = 0u8;
        let mut block_bit_count = 0u8;
        let mut pending_halfword_low_byte = None;

        while remaining_byte_count != 0 {
            if block_bit_count == 0 {
                block_header = self.memory_map.read_u8(source_address)?;
                source_address = checked_transfer_address(source_address, 1, "Lz77 source")?;
                block_bit_count = 8;
            }

            if block_header & 0x80 != 0 {
                let compressed_block = read_big_endian_lz77_block(&self.memory_map, source_address)?;
                source_address = checked_transfer_address(source_address, 2, "Lz77 source")?;
                let displacement = u32::from(compressed_block & 0x0FFF) + 1;
                let mut copied_byte_count = u32::from((compressed_block >> 12) & 0x000F) + 3;
                let mut copy_source_address = destination_address.checked_sub(displacement).ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba machine Lz77 source underflowed while copying with destination 0x{destination_address:08X} and displacement 0x{displacement:04X}"
                    ))
                })?;

                while copied_byte_count != 0 && remaining_byte_count != 0 {
                    let copied_byte = read_lz77_decompressed_byte(
                        &self.memory_map,
                        copy_source_address,
                        destination_access_width,
                        destination_address,
                        pending_halfword_low_byte,
                    )?;
                    write_decompressed_byte(self, destination_address, destination_access_width, copied_byte, &mut pending_halfword_low_byte)?;
                    copy_source_address = checked_transfer_address(copy_source_address, 1, "Lz77 copy source")?;
                    destination_address = checked_transfer_address(destination_address, 1, "Lz77 destination")?;
                    copied_byte_count -= 1;
                    remaining_byte_count -= 1;
                }
            } else {
                let copied_byte = self.memory_map.read_u8(source_address)?;
                source_address = checked_transfer_address(source_address, 1, "Lz77 source")?;
                write_decompressed_byte(self, destination_address, destination_access_width, copied_byte, &mut pending_halfword_low_byte)?;
                destination_address = checked_transfer_address(destination_address, 1, "Lz77 destination")?;
                remaining_byte_count -= 1;
            }

            block_header <<= 1;
            block_bit_count -= 1;
        }

        self.arm7tdmi_register_file.write_register(0, source_address)?;
        self.arm7tdmi_register_file
            .write_register(1, destination_address)?;
        self.arm7tdmi_register_file.write_register(3, 0)
    }

    pub(super) fn apply_rl_uncomp(
        &mut self,
        source_address: u32,
        destination_address: u32,
        destination_access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address;
        let mut destination_address = destination_address;
        let header = read_little_endian_word(&self.memory_map, source_address & !0x3)?;
        let mut remaining_byte_count = header >> 8;
        let mut trailing_padding_byte_count = 4u32.wrapping_sub(remaining_byte_count) & 0x3;
        source_address = checked_transfer_address(source_address, 4, "Rl source")?;
        let mut pending_halfword_low_byte = None;

        while remaining_byte_count != 0 {
            let mut block_header = self.memory_map.read_u8(source_address)?;
            source_address = checked_transfer_address(source_address, 1, "Rl source")?;

            if block_header & 0x80 != 0 {
                block_header &= 0x7F;
                let repeated_byte = self.memory_map.read_u8(source_address)?;
                source_address = checked_transfer_address(source_address, 1, "Rl source")?;
                let mut repeated_byte_count = u32::from(block_header) + 3;
                while repeated_byte_count != 0 && remaining_byte_count != 0 {
                    write_decompressed_byte(
                        self,
                        destination_address,
                        destination_access_width,
                        repeated_byte,
                        &mut pending_halfword_low_byte,
                    )?;
                    destination_address = checked_transfer_address(destination_address, 1, "Rl destination")?;
                    repeated_byte_count -= 1;
                    remaining_byte_count -= 1;
                }
            } else {
                let mut literal_byte_count = u32::from(block_header) + 1;
                while literal_byte_count != 0 && remaining_byte_count != 0 {
                    let literal_byte = self.memory_map.read_u8(source_address)?;
                    source_address = checked_transfer_address(source_address, 1, "Rl source")?;
                    write_decompressed_byte(
                        self,
                        destination_address,
                        destination_access_width,
                        literal_byte,
                        &mut pending_halfword_low_byte,
                    )?;
                    destination_address = checked_transfer_address(destination_address, 1, "Rl destination")?;
                    literal_byte_count -= 1;
                    remaining_byte_count -= 1;
                }
            }
        }

        if destination_access_width == Arm7tdmiMemoryAccessWidth::Halfword {
            if destination_address & 0x1 != 0 {
                trailing_padding_byte_count = trailing_padding_byte_count.saturating_sub(1);
                destination_address = checked_transfer_address(destination_address, 1, "Rl destination")?;
            }

            while trailing_padding_byte_count != 0 {
                self.store_hle_value(destination_address, Arm7tdmiMemoryAccessWidth::Halfword, 0)?;
                destination_address = checked_transfer_address(destination_address, 2, "Rl destination")?;
                trailing_padding_byte_count = trailing_padding_byte_count.saturating_sub(2);
            }
        } else {
            while trailing_padding_byte_count != 0 {
                self.write_hle_byte(destination_address, 0)?;
                destination_address = checked_transfer_address(destination_address, 1, "Rl destination")?;
                trailing_padding_byte_count -= 1;
            }
        }

        self.arm7tdmi_register_file.write_register(0, source_address)?;
        self.arm7tdmi_register_file
            .write_register(1, destination_address)
    }
}

pub(super) fn hle_decompression_extra_cycle_count(
    machine: &GbaMachine,
    software_interrupt: GbaMachineHleSoftwareInterrupt,
) -> Result<Option<u32>, DolrusError> {
    match software_interrupt {
        GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
            source_address,
            destination_address,
        } => machine
            .estimate_lz77_uncomp_extra_cycle_count(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Halfword)
            .map(Some),
        GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
            source_address,
            destination_address,
        } => machine
            .estimate_lz77_uncomp_extra_cycle_count(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Byte)
            .map(Some),
        _ => Ok(None),
    }
}

fn normalized_huffman_data_bit_width(data_bit_width: u32) -> Result<u32, DolrusError> {
    if data_bit_width == 0 {
        return Ok(8);
    }

    if data_bit_width == 1 || 32 % data_bit_width != 0 {
        return Err(DolrusError::new(format!("gba machine Huff data bit width {data_bit_width} is unsupported")));
    }

    Ok(data_bit_width)
}

fn validate_huffman_output_byte_count(output_byte_count: u32) -> Result<(), DolrusError> {
    if output_byte_count & 0x3 == 0 {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "gba machine Huff output byte count {output_byte_count} is not word-aligned"
    )))
}

fn checked_huffman_child_pair_base_address(
    node_address: u32,
    node: u8,
) -> Result<u32, DolrusError> {
    let child_pair_offset = u32::from(node & GBA_HUFFMAN_NODE_OFFSET_MASK)
        .checked_mul(2)
        .and_then(|offset| offset.checked_add(2))
        .ok_or_else(|| DolrusError::new("gba machine Huff child pair offset overflowed"))?;
    checked_transfer_address(node_address & !0x1, child_pair_offset, "Huff tree")
}

const fn huffman_node_left_is_terminal(node: u8) -> bool {
    node & GBA_HUFFMAN_NODE_LEFT_TERMINAL_FLAG != 0
}

const fn huffman_node_right_is_terminal(node: u8) -> bool {
    node & GBA_HUFFMAN_NODE_RIGHT_TERMINAL_FLAG != 0
}

fn read_big_endian_lz77_block(
    memory_map: &GbaMemoryMap,
    address: u32,
) -> Result<u16, DolrusError> {
    let high_byte = u16::from(memory_map.read_u8(address)?);
    let low_byte = u16::from(memory_map.read_u8(checked_transfer_address(address, 1, "Lz77 source")?)?);
    Ok((high_byte << 8) | low_byte)
}

fn read_lz77_decompressed_byte(
    memory_map: &GbaMemoryMap,
    address: u32,
    destination_access_width: Arm7tdmiMemoryAccessWidth,
    destination_address: u32,
    pending_halfword_low_byte: Option<u8>,
) -> Result<u8, DolrusError> {
    if destination_access_width == Arm7tdmiMemoryAccessWidth::Halfword {
        if let Some(pending_low_byte) = pending_halfword_low_byte {
            let pending_halfword_address = destination_address & !0x1;
            if address == pending_halfword_address {
                return Ok(pending_low_byte);
            }
        }
    }

    read_decompressed_byte(memory_map, address, destination_access_width)
}

fn estimate_lz77_uncomp_extra_cycle_count_for_state(
    memory_map: &GbaMemoryMap,
    register_bank: &GbaIoRegisterBank,
    source_address: u32,
    destination_address: u32,
    destination_access_width: Arm7tdmiMemoryAccessWidth,
) -> Result<u32, DolrusError> {
    let mut source_address = source_address;
    let mut destination_address = destination_address;
    let mut cycle_count = 20u32;
    accumulate_lz77_cycle_count(
        &mut cycle_count,
        lz77_load_cycle_count(register_bank, source_address, Arm7tdmiMemoryAccessWidth::Word),
        "header load",
    )?;
    let header = read_little_endian_word(memory_map, source_address)?;
    let mut remaining_byte_count = header >> 8;
    source_address = checked_transfer_address(source_address, 4, "Lz77 source")?;
    let mut block_header = 0u8;
    let mut block_bit_count = 0u8;
    let mut pending_halfword_low_byte = None;

    while remaining_byte_count != 0 {
        accumulate_lz77_cycle_count(&mut cycle_count, 14, "outer loop overhead")?;
        if block_bit_count == 0 {
            accumulate_lz77_cycle_count(
                &mut cycle_count,
                lz77_load_cycle_count(register_bank, source_address, Arm7tdmiMemoryAccessWidth::Byte),
                "block header load",
            )?;
            block_header = memory_map.read_u8(source_address)?;
            source_address = checked_transfer_address(source_address, 1, "Lz77 source")?;
            block_bit_count = 8;
            continue;
        }

        accumulate_lz77_cycle_count(&mut cycle_count, 18, "block dispatch overhead")?;
        if block_header & 0x80 != 0 {
            let second_block_byte_address = checked_transfer_address(source_address, 1, "Lz77 source")?;
            accumulate_lz77_cycle_count(
                &mut cycle_count,
                lz77_load_cycle_count(register_bank, second_block_byte_address, Arm7tdmiMemoryAccessWidth::Byte),
                "compressed block low-byte load",
            )?;
            accumulate_lz77_cycle_count(
                &mut cycle_count,
                lz77_load_cycle_count(register_bank, source_address, Arm7tdmiMemoryAccessWidth::Byte),
                "compressed block high-byte load",
            )?;
            let compressed_block = read_big_endian_lz77_block(memory_map, source_address)?;
            source_address = checked_transfer_address(source_address, 2, "Lz77 source")?;
            let displacement = u32::from(compressed_block & 0x0FFF) + 1;
            let mut copied_byte_count = u32::from((compressed_block >> 12) & 0x000F) + 3;
            let mut copy_source_address = destination_address.checked_sub(displacement).ok_or_else(|| {
                DolrusError::new(format!(
                    "gba machine Lz77 source underflowed while estimating cycles with destination 0x{destination_address:08X} and displacement 0x{displacement:04X}"
                ))
            })?;

            while copied_byte_count != 0 && remaining_byte_count != 0 {
                accumulate_lz77_cycle_count(&mut cycle_count, 10, "compressed byte overhead")?;
                let copied_byte = read_lz77_decompressed_byte(
                    memory_map,
                    copy_source_address,
                    destination_access_width,
                    destination_address,
                    pending_halfword_low_byte,
                )?;
                if destination_access_width == Arm7tdmiMemoryAccessWidth::Halfword {
                    accumulate_lz77_cycle_count(
                        &mut cycle_count,
                        lz77_load_cycle_count(register_bank, copy_source_address & !1, Arm7tdmiMemoryAccessWidth::Halfword),
                        "VRAM copy source load",
                    )?;
                    if destination_address & 0x1 != 0 {
                        accumulate_lz77_cycle_count(
                            &mut cycle_count,
                            lz77_store_cycle_count(register_bank, destination_address ^ 1, Arm7tdmiMemoryAccessWidth::Halfword),
                            "VRAM packed store",
                        )?;
                    }
                    accumulate_lz77_cycle_count(&mut cycle_count, 4, "VRAM packing overhead")?;
                } else {
                    accumulate_lz77_cycle_count(
                        &mut cycle_count,
                        lz77_load_cycle_count(register_bank, copy_source_address, Arm7tdmiMemoryAccessWidth::Byte),
                        "WRAM copy source load",
                    )?;
                    accumulate_lz77_cycle_count(
                        &mut cycle_count,
                        lz77_store_cycle_count(register_bank, destination_address, Arm7tdmiMemoryAccessWidth::Byte),
                        "WRAM byte store",
                    )?;
                }

                note_lz77_destination_byte(destination_access_width, destination_address, copied_byte, &mut pending_halfword_low_byte);
                copy_source_address = checked_transfer_address(copy_source_address, 1, "Lz77 copy source")?;
                destination_address = checked_transfer_address(destination_address, 1, "Lz77 destination")?;
                copied_byte_count -= 1;
                remaining_byte_count -= 1;
            }
        } else {
            accumulate_lz77_cycle_count(
                &mut cycle_count,
                lz77_load_cycle_count(register_bank, source_address, Arm7tdmiMemoryAccessWidth::Byte),
                "literal byte load",
            )?;
            let copied_byte = memory_map.read_u8(source_address)?;
            source_address = checked_transfer_address(source_address, 1, "Lz77 source")?;
            if destination_access_width == Arm7tdmiMemoryAccessWidth::Halfword {
                if destination_address & 0x1 != 0 {
                    accumulate_lz77_cycle_count(
                        &mut cycle_count,
                        lz77_store_cycle_count(register_bank, destination_address ^ 1, Arm7tdmiMemoryAccessWidth::Halfword),
                        "literal VRAM packed store",
                    )?;
                }
            } else {
                accumulate_lz77_cycle_count(
                    &mut cycle_count,
                    lz77_store_cycle_count(register_bank, destination_address, Arm7tdmiMemoryAccessWidth::Byte),
                    "literal WRAM byte store",
                )?;
            }

            note_lz77_destination_byte(destination_access_width, destination_address, copied_byte, &mut pending_halfword_low_byte);
            destination_address = checked_transfer_address(destination_address, 1, "Lz77 destination")?;
            remaining_byte_count -= 1;
        }

        block_header <<= 1;
        block_bit_count -= 1;
    }

    Ok(cycle_count)
}

fn lz77_load_cycle_count(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> u32 {
    access_cycle_count_for_register_bank(
        register_bank,
        address,
        access_width,
        GbaMachineArm7tdmiAccessSource::DataLoad,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
}

fn lz77_store_cycle_count(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> u32 {
    access_cycle_count_for_register_bank(
        register_bank,
        address,
        access_width,
        GbaMachineArm7tdmiAccessSource::DataStore,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
}

fn note_lz77_destination_byte(
    destination_access_width: Arm7tdmiMemoryAccessWidth,
    destination_address: u32,
    byte: u8,
    pending_halfword_low_byte: &mut Option<u8>,
) {
    if destination_access_width != Arm7tdmiMemoryAccessWidth::Halfword {
        return;
    }

    if destination_address & 0x1 == 0 {
        *pending_halfword_low_byte = Some(byte);
    } else {
        *pending_halfword_low_byte = None;
    }
}

fn accumulate_lz77_cycle_count(
    cycle_count: &mut u32,
    additional_cycle_count: u32,
    cycle_label: &str,
) -> Result<(), DolrusError> {
    *cycle_count = cycle_count
        .checked_add(additional_cycle_count)
        .ok_or_else(|| DolrusError::new(format!("gba machine Lz77 {cycle_label} cycle count overflowed")))?;
    Ok(())
}
