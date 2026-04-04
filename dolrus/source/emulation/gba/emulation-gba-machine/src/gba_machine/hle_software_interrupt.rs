use core::f32::consts::PI;

use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_audio::GbaAudioController;
use emulation_gba_dma::GbaDmaController;
use emulation_gba_firmware::{GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM};
use emulation_gba_io::GbaIoRegisterBank;
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use super::{GbaMachine, arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x0204_0000;
const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_GENERAL_PURPOSE_END_ADDRESS: u32 = 0x0300_7E00;
const GBA_PALETTE_RAM_START_ADDRESS: u32 = 0x0500_0000;
const GBA_PALETTE_RAM_END_ADDRESS: u32 = 0x0500_0400;
const GBA_VRAM_START_ADDRESS: u32 = 0x0600_0000;
const GBA_VRAM_END_ADDRESS: u32 = 0x0601_8000;
const GBA_OAM_START_ADDRESS: u32 = 0x0700_0000;
const GBA_OAM_END_ADDRESS: u32 = 0x0700_0400;
const GBA_BIT_UNPACK_APPLY_TO_ZERO_FLAG: u32 = 0x8000_0000;
const GBA_BIT_UNPACK_BIAS_VALUE_MASK: u32 = 0x7FFF_FFFF;
const GBA_CPU_SET_FILL_CONTROL_MASK: u32 = 0x0100_0000;
const GBA_CPU_SET_WORD_TRANSFER_CONTROL_MASK: u32 = 0x0400_0000;
const GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK: u32 = 0x000F_FFFF;
const GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT: u32 = 8;
const GBA_CPU_SET_R3_CLOBBER_VALUE: u32 = 0x0000_0170;
const GBA_HUFFMAN_NODE_OFFSET_MASK: u8 = 0x3F;
const GBA_HUFFMAN_NODE_RIGHT_TERMINAL_FLAG: u8 = 0x40;
const GBA_HUFFMAN_NODE_LEFT_TERMINAL_FLAG: u8 = 0x80;

impl GbaMachine {
    pub(super) fn apply_hle_software_interrupt(
        &mut self,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<(), DolrusError> {
        match software_interrupt {
            GbaMachineHleSoftwareInterrupt::ArcTan { input } => self.apply_arc_tan(input),
            GbaMachineHleSoftwareInterrupt::ArcTan2 { x, y } => self.apply_arc_tan2(x, y),
            GbaMachineHleSoftwareInterrupt::BgAffineSet {
                destination_address,
                source_address,
                transform_count,
            } => self.apply_bg_affine_set(source_address, destination_address, transform_count),
            GbaMachineHleSoftwareInterrupt::BitUnPack {
                destination_address,
                info_address,
                source_address,
            } => self.apply_bit_unpack(source_address, destination_address, info_address),
            GbaMachineHleSoftwareInterrupt::CpuFastSet {
                control,
                destination_address,
                source_address,
            } => self.apply_cpu_fast_set(source_address, destination_address, control),
            GbaMachineHleSoftwareInterrupt::CpuSet {
                control,
                destination_address,
                source_address,
            } => self.apply_cpu_set(source_address, destination_address, control),
            GbaMachineHleSoftwareInterrupt::Div { denominator, numerator } => self.apply_division(numerator, denominator),
            GbaMachineHleSoftwareInterrupt::DivArm { denominator, numerator } => self.apply_division(numerator, denominator),
            GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter {
                destination_address,
                source_address,
            } => self.apply_diff_unfilter(
                source_address,
                destination_address,
                Arm7tdmiMemoryAccessWidth::Halfword,
                Arm7tdmiMemoryAccessWidth::Halfword,
            ),
            GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram {
                destination_address,
                source_address,
            } => self.apply_diff_unfilter(
                source_address,
                destination_address,
                Arm7tdmiMemoryAccessWidth::Byte,
                Arm7tdmiMemoryAccessWidth::Halfword,
            ),
            GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram {
                destination_address,
                source_address,
            } => self.apply_diff_unfilter(
                source_address,
                destination_address,
                Arm7tdmiMemoryAccessWidth::Byte,
                Arm7tdmiMemoryAccessWidth::Byte,
            ),
            GbaMachineHleSoftwareInterrupt::GetBiosChecksum => self.apply_get_bios_checksum(),
            GbaMachineHleSoftwareInterrupt::HuffUnComp {
                destination_address,
                source_address,
            } => self.apply_huff_uncomp(source_address, destination_address),
            GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
                destination_address,
                source_address,
            } => self.apply_lz77_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Halfword),
            GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
                destination_address,
                source_address,
            } => self.apply_lz77_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Byte),
            GbaMachineHleSoftwareInterrupt::ObjAffineSet {
                destination_address,
                destination_stride,
                source_address,
                transform_count,
            } => self.apply_obj_affine_set(source_address, destination_address, transform_count, destination_stride),
            GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags } => self.apply_register_ram_reset(reset_flags),
            GbaMachineHleSoftwareInterrupt::RlUnCompVram {
                destination_address,
                source_address,
            } => self.apply_rl_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Halfword),
            GbaMachineHleSoftwareInterrupt::RlUnCompWram {
                destination_address,
                source_address,
            } => self.apply_rl_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Byte),
            GbaMachineHleSoftwareInterrupt::Sqrt { input } => self.apply_sqrt(input),
        }
    }

    fn apply_arc_tan(
        &mut self,
        input: u32,
    ) -> Result<(), DolrusError> {
        let (result, scratch_r1, scratch_r3) = evaluate_arc_tan(bits_to_i32(input));
        self.arm7tdmi_register_file
            .write_register(0, result as i32 as u32)?;
        self.arm7tdmi_register_file
            .write_register(1, scratch_r1 as u32)?;
        self.arm7tdmi_register_file.write_register(3, scratch_r3 as u32)
    }

    fn apply_arc_tan2(
        &mut self,
        x: u32,
        y: u32,
    ) -> Result<(), DolrusError> {
        let mut scratch_r1 = bits_to_i32(y);
        let result = evaluate_arc_tan2(bits_to_i32(x), bits_to_i32(y), &mut scratch_r1);
        self.arm7tdmi_register_file
            .write_register(0, u32::from(result))?;
        self.arm7tdmi_register_file
            .write_register(1, scratch_r1 as u32)?;
        self.arm7tdmi_register_file
            .write_register(3, GBA_CPU_SET_R3_CLOBBER_VALUE)
    }

    fn apply_cpu_fast_set(
        &mut self,
        source_address: u32,
        destination_address: u32,
        control: u32,
    ) -> Result<(), DolrusError> {
        let transfer_word_count = round_up_cpu_fast_set_transfer_word_count(control & GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK)?;
        let aligned_source_address = source_address & !0x3;
        let aligned_destination_address = destination_address & !0x3;

        if control & GBA_CPU_SET_FILL_CONTROL_MASK != 0 {
            let fill_word = self
                .memory_map
                .load(aligned_source_address, Arm7tdmiMemoryAccessWidth::Word)?;
            for transfer_word_index in 0..transfer_word_count {
                let word_address = checked_transfer_address(
                    aligned_destination_address,
                    transfer_word_index.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count()),
                    "CpuFastSet destination",
                )?;
                self.memory_map
                    .store(word_address, Arm7tdmiMemoryAccessWidth::Word, fill_word)?;
            }
            self.arm7tdmi_register_file.write_register(
                1,
                aligned_destination_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
            )?;
        } else {
            for transfer_word_index in 0..transfer_word_count {
                let byte_offset = transfer_word_index.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count());
                let source_word_address = checked_transfer_address(aligned_source_address, byte_offset, "CpuFastSet source")?;
                let destination_word_address = checked_transfer_address(aligned_destination_address, byte_offset, "CpuFastSet destination")?;
                let copied_word = self
                    .memory_map
                    .load(source_word_address, Arm7tdmiMemoryAccessWidth::Word)?;
                self.memory_map
                    .store(destination_word_address, Arm7tdmiMemoryAccessWidth::Word, copied_word)?;
            }
            self.arm7tdmi_register_file.write_register(
                0,
                aligned_source_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
            )?;
            self.arm7tdmi_register_file.write_register(
                1,
                aligned_destination_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
            )?;
        }

        self.arm7tdmi_register_file.write_register(
            2,
            aligned_destination_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
        )
    }

    fn apply_bit_unpack(
        &mut self,
        source_address: u32,
        destination_address: u32,
        info_address: u32,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address;
        let mut destination_address = destination_address;
        let mut remaining_source_byte_count = u32::from(read_little_endian_halfword(&self.memory_map, info_address)?);
        let source_width = u32::from(
            self.memory_map
                .read_u8(checked_transfer_address(info_address, 2, "BitUnPack info source width")?)?,
        );
        let destination_width = u32::from(
            self.memory_map
                .read_u8(checked_transfer_address(info_address, 3, "BitUnPack info destination width")?)?,
        );
        validate_bit_unpack_width(source_width, "source")?;
        validate_bit_unpack_width(destination_width, "destination")?;
        let bias = read_little_endian_word(&self.memory_map, checked_transfer_address(info_address, 4, "BitUnPack info bias")?)?;
        let mut packed_source_bits = 0u8;
        let mut remaining_packed_source_bit_count = 0u32;
        let mut packed_destination_bits = 0u32;
        let mut used_destination_bit_count = 0u32;
        let source_mask = bit_unpack_mask(source_width)?;

        while remaining_source_byte_count != 0 || remaining_packed_source_bit_count != 0 {
            if remaining_packed_source_bit_count == 0 {
                packed_source_bits = self.memory_map.read_u8(source_address)?;
                remaining_packed_source_bit_count = 8;
                source_address = checked_transfer_address(source_address, 1, "BitUnPack source")?;
                remaining_source_byte_count -= 1;
            }

            let mut scaled_value = u32::from(packed_source_bits) & source_mask;
            packed_source_bits >>= source_width;
            if scaled_value != 0 || bias & GBA_BIT_UNPACK_APPLY_TO_ZERO_FLAG != 0 {
                scaled_value = scaled_value.wrapping_add(bias & GBA_BIT_UNPACK_BIAS_VALUE_MASK);
            }
            remaining_packed_source_bit_count -= source_width;
            packed_destination_bits |= scaled_value << used_destination_bit_count;
            used_destination_bit_count += destination_width;

            if used_destination_bit_count == 32 {
                self.memory_map
                    .store(destination_address, Arm7tdmiMemoryAccessWidth::Word, packed_destination_bits)?;
                destination_address = checked_transfer_address(destination_address, 4, "BitUnPack destination")?;
                packed_destination_bits = 0;
                used_destination_bit_count = 0;
            }
        }

        self.arm7tdmi_register_file.write_register(0, source_address)?;
        self.arm7tdmi_register_file
            .write_register(1, destination_address)
    }

    fn apply_bg_affine_set(
        &mut self,
        source_address: u32,
        destination_address: u32,
        transform_count: u32,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address;
        let mut destination_address = destination_address;

        for _ in 0..transform_count {
            let origin_x = signed_fixed_point_word_to_f32(read_little_endian_word(&self.memory_map, source_address)?);
            let origin_y = signed_fixed_point_word_to_f32(read_little_endian_word(
                &self.memory_map,
                checked_transfer_address(source_address, 4, "BgAffineSet source")?,
            )?);
            let center_x = signed_halfword_to_f32(read_little_endian_halfword(
                &self.memory_map,
                checked_transfer_address(source_address, 8, "BgAffineSet source")?,
            )?);
            let center_y = signed_halfword_to_f32(read_little_endian_halfword(
                &self.memory_map,
                checked_transfer_address(source_address, 10, "BgAffineSet source")?,
            )?);
            let scale_x = signed_fixed_point_halfword_to_f32(read_little_endian_halfword(
                &self.memory_map,
                checked_transfer_address(source_address, 12, "BgAffineSet source")?,
            )?);
            let scale_y = signed_fixed_point_halfword_to_f32(read_little_endian_halfword(
                &self.memory_map,
                checked_transfer_address(source_address, 14, "BgAffineSet source")?,
            )?);
            let theta = f32::from(read_little_endian_halfword(&self.memory_map, checked_transfer_address(source_address, 16, "BgAffineSet source")?)? >> 8)
                / 128.0
                * PI;

            let cos_theta = theta.cos();
            let sin_theta = theta.sin();
            let matrix_a = cos_theta * scale_x;
            let matrix_b = -sin_theta * scale_x;
            let matrix_c = sin_theta * scale_y;
            let matrix_d = cos_theta * scale_y;
            let translate_x = origin_x - (matrix_a * center_x + matrix_b * center_y);
            let translate_y = origin_y - (matrix_c * center_x + matrix_d * center_y);

            store_signed_halfword(&mut self.memory_map, destination_address, (matrix_a * 256.0) as i16)?;
            store_signed_halfword(
                &mut self.memory_map,
                checked_transfer_address(destination_address, 2, "BgAffineSet destination")?,
                (matrix_b * 256.0) as i16,
            )?;
            store_signed_halfword(
                &mut self.memory_map,
                checked_transfer_address(destination_address, 4, "BgAffineSet destination")?,
                (matrix_c * 256.0) as i16,
            )?;
            store_signed_halfword(
                &mut self.memory_map,
                checked_transfer_address(destination_address, 6, "BgAffineSet destination")?,
                (matrix_d * 256.0) as i16,
            )?;
            store_signed_word(
                &mut self.memory_map,
                checked_transfer_address(destination_address, 8, "BgAffineSet destination")?,
                (translate_x * 256.0) as i32,
            )?;
            store_signed_word(
                &mut self.memory_map,
                checked_transfer_address(destination_address, 12, "BgAffineSet destination")?,
                (translate_y * 256.0) as i32,
            )?;

            source_address = checked_transfer_address(source_address, 20, "BgAffineSet source")?;
            destination_address = checked_transfer_address(destination_address, 16, "BgAffineSet destination")?;
        }

        Ok(())
    }

    fn apply_cpu_set(
        &mut self,
        source_address: u32,
        destination_address: u32,
        control: u32,
    ) -> Result<(), DolrusError> {
        let transfer_unit_count = control & GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK;
        let transfer_access_width = if control & GBA_CPU_SET_WORD_TRANSFER_CONTROL_MASK != 0 {
            Arm7tdmiMemoryAccessWidth::Word
        } else {
            Arm7tdmiMemoryAccessWidth::Halfword
        };
        let aligned_source_address = source_address & !transfer_access_width.byte_count().wrapping_sub(1);
        let aligned_destination_address = destination_address & !transfer_access_width.byte_count().wrapping_sub(1);

        if control & GBA_CPU_SET_FILL_CONTROL_MASK != 0 {
            let fill_value = self
                .memory_map
                .load(aligned_source_address, transfer_access_width)?;
            for transfer_unit_index in 0..transfer_unit_count {
                let transfer_address = checked_transfer_address(
                    aligned_destination_address,
                    transfer_unit_index.wrapping_mul(transfer_access_width.byte_count()),
                    "CpuSet destination",
                )?;
                self.memory_map
                    .store(transfer_address, transfer_access_width, fill_value)?;
            }
        } else {
            for transfer_unit_index in 0..transfer_unit_count {
                let byte_offset = transfer_unit_index.wrapping_mul(transfer_access_width.byte_count());
                let source_transfer_address = checked_transfer_address(aligned_source_address, byte_offset, "CpuSet source")?;
                let destination_transfer_address = checked_transfer_address(aligned_destination_address, byte_offset, "CpuSet destination")?;
                let copied_value = self
                    .memory_map
                    .load(source_transfer_address, transfer_access_width)?;
                self.memory_map
                    .store(destination_transfer_address, transfer_access_width, copied_value)?;
            }
        }

        if transfer_access_width == Arm7tdmiMemoryAccessWidth::Word {
            let transfer_byte_count = transfer_unit_count.wrapping_mul(transfer_access_width.byte_count());
            let next_destination_address = aligned_destination_address.wrapping_add(transfer_byte_count);
            let next_source_address = if control & GBA_CPU_SET_FILL_CONTROL_MASK != 0 {
                aligned_source_address.wrapping_add(transfer_access_width.byte_count())
            } else {
                aligned_source_address.wrapping_add(transfer_byte_count)
            };
            self.arm7tdmi_register_file
                .write_register(0, next_source_address)?;
            self.arm7tdmi_register_file
                .write_register(1, next_destination_address)?;
        }

        self.arm7tdmi_register_file
            .write_register(3, GBA_CPU_SET_R3_CLOBBER_VALUE)
    }

    fn apply_division(
        &mut self,
        numerator: u32,
        denominator: u32,
    ) -> Result<(), DolrusError> {
        let signed_numerator = bits_to_i32(numerator);
        let signed_denominator = bits_to_i32(denominator);

        if signed_denominator == 0 {
            let quotient = if signed_numerator < 0 { -1 } else { 1 };
            self.arm7tdmi_register_file.write_register(0, quotient as u32)?;
            self.arm7tdmi_register_file
                .write_register(1, signed_numerator as u32)?;
            self.arm7tdmi_register_file.write_register(3, 1)?;
            return Ok(());
        }

        if signed_denominator == -1 && signed_numerator == i32::MIN {
            self.arm7tdmi_register_file.write_register(0, i32::MIN as u32)?;
            self.arm7tdmi_register_file.write_register(1, 0)?;
            self.arm7tdmi_register_file.write_register(3, i32::MIN as u32)?;
            return Ok(());
        }

        let quotient = signed_numerator / signed_denominator;
        let remainder = signed_numerator % signed_denominator;
        self.arm7tdmi_register_file.write_register(0, quotient as u32)?;
        self.arm7tdmi_register_file
            .write_register(1, remainder as u32)?;
        self.arm7tdmi_register_file
            .write_register(3, quotient.wrapping_abs() as u32)
    }

    fn apply_get_bios_checksum(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file
            .write_register(0, GBA_OFFICIAL_BIOS_CHECKSUM)?;
        self.arm7tdmi_register_file.write_register(1, 1)?;
        self.arm7tdmi_register_file
            .write_register(3, GBA_FIRMWARE_BIOS_BYTE_COUNT as u32)
    }

    fn apply_huff_uncomp(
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
                    self.memory_map
                        .store(destination_address, Arm7tdmiMemoryAccessWidth::Word, packed_output_word)?;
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

    fn apply_diff_unfilter(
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
                    self.memory_map
                        .store(destination_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(packed_halfword))?;
                    destination_address = checked_transfer_address(destination_address, output_access_width.byte_count(), "DiffUnFilter destination")?;
                    remaining_byte_count = remaining_byte_count
                        .checked_sub(output_access_width.byte_count())
                        .ok_or_else(|| DolrusError::new("gba machine DiffUnFilter remaining byte count underflowed"))?;
                }
            } else if output_access_width == Arm7tdmiMemoryAccessWidth::Byte {
                self.memory_map
                    .write_u8(destination_address, next_value as u8)?;
                destination_address = checked_transfer_address(destination_address, output_access_width.byte_count(), "DiffUnFilter destination")?;
                remaining_byte_count = remaining_byte_count
                    .checked_sub(output_access_width.byte_count())
                    .ok_or_else(|| DolrusError::new("gba machine DiffUnFilter remaining byte count underflowed"))?;
            } else if output_access_width == Arm7tdmiMemoryAccessWidth::Halfword {
                self.memory_map
                    .store(destination_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(next_value))?;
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

    fn apply_obj_affine_set(
        &mut self,
        source_address: u32,
        destination_address: u32,
        transform_count: u32,
        destination_stride: u32,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address;
        let mut destination_address = destination_address;
        let destination_entry_byte_count = destination_stride
            .checked_mul(4)
            .ok_or_else(|| DolrusError::new("gba machine ObjAffineSet destination stride overflowed"))?;

        for _ in 0..transform_count {
            let scale_x = signed_fixed_point_halfword_to_f32(read_little_endian_halfword(&self.memory_map, source_address)?);
            let scale_y = signed_fixed_point_halfword_to_f32(read_little_endian_halfword(
                &self.memory_map,
                checked_transfer_address(source_address, 2, "ObjAffineSet source")?,
            )?);
            let theta = f32::from(read_little_endian_halfword(&self.memory_map, checked_transfer_address(source_address, 4, "ObjAffineSet source")?)? >> 8)
                / 128.0
                * PI;

            let cos_theta = theta.cos();
            let sin_theta = theta.sin();
            let matrix_a = (cos_theta * scale_x * 256.0) as i16;
            let matrix_b = (-sin_theta * scale_x * 256.0) as i16;
            let matrix_c = (sin_theta * scale_y * 256.0) as i16;
            let matrix_d = (cos_theta * scale_y * 256.0) as i16;

            store_signed_halfword(&mut self.memory_map, destination_address, matrix_a)?;
            store_signed_halfword(
                &mut self.memory_map,
                checked_transfer_address(destination_address, destination_stride, "ObjAffineSet destination")?,
                matrix_b,
            )?;
            store_signed_halfword(
                &mut self.memory_map,
                checked_transfer_address(
                    destination_address,
                    destination_stride
                        .checked_mul(2)
                        .ok_or_else(|| DolrusError::new("gba machine ObjAffineSet destination stride overflowed"))?,
                    "ObjAffineSet destination",
                )?,
                matrix_c,
            )?;
            store_signed_halfword(
                &mut self.memory_map,
                checked_transfer_address(
                    destination_address,
                    destination_stride
                        .checked_mul(3)
                        .ok_or_else(|| DolrusError::new("gba machine ObjAffineSet destination stride overflowed"))?,
                    "ObjAffineSet destination",
                )?,
                matrix_d,
            )?;

            source_address = checked_transfer_address(source_address, 8, "ObjAffineSet source")?;
            destination_address = checked_transfer_address(destination_address, destination_entry_byte_count, "ObjAffineSet destination")?;
        }

        Ok(())
    }

    fn apply_lz77_uncomp(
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
                let compressed_block = read_little_endian_halfword(&self.memory_map, source_address)?;
                source_address = checked_transfer_address(source_address, 2, "Lz77 source")?;
                let displacement = u32::from(compressed_block & 0x0FFF) + 1;
                let mut copied_byte_count = u32::from((compressed_block >> 12) & 0x000F) + 3;
                let mut copy_source_address = destination_address.checked_sub(displacement).ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba machine Lz77 source underflowed while copying with destination 0x{destination_address:08X} and displacement 0x{displacement:04X}"
                    ))
                })?;

                while copied_byte_count != 0 && remaining_byte_count != 0 {
                    let copied_byte = read_decompressed_byte(&self.memory_map, copy_source_address, destination_access_width)?;
                    write_decompressed_byte(
                        &mut self.memory_map,
                        destination_address,
                        destination_access_width,
                        copied_byte,
                        &mut pending_halfword_low_byte,
                    )?;
                    copy_source_address = checked_transfer_address(copy_source_address, 1, "Lz77 copy source")?;
                    destination_address = checked_transfer_address(destination_address, 1, "Lz77 destination")?;
                    copied_byte_count -= 1;
                    remaining_byte_count -= 1;
                }
            } else {
                let copied_byte = self.memory_map.read_u8(source_address)?;
                source_address = checked_transfer_address(source_address, 1, "Lz77 source")?;
                write_decompressed_byte(
                    &mut self.memory_map,
                    destination_address,
                    destination_access_width,
                    copied_byte,
                    &mut pending_halfword_low_byte,
                )?;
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

    fn apply_rl_uncomp(
        &mut self,
        source_address: u32,
        destination_address: u32,
        destination_access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let mut source_address = source_address;
        let mut destination_address = destination_address;
        let header = read_little_endian_word(&self.memory_map, source_address & !0x3)?;
        let mut remaining_byte_count = header >> 8;
        let mut trailing_padding_byte_count = (4 - remaining_byte_count) & 0x3;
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
                        &mut self.memory_map,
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
                        &mut self.memory_map,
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
                self.memory_map
                    .store(destination_address, Arm7tdmiMemoryAccessWidth::Halfword, 0)?;
                destination_address = checked_transfer_address(destination_address, 2, "Rl destination")?;
                trailing_padding_byte_count = trailing_padding_byte_count.saturating_sub(2);
            }
        } else {
            while trailing_padding_byte_count != 0 {
                self.memory_map.write_u8(destination_address, 0)?;
                destination_address = checked_transfer_address(destination_address, 1, "Rl destination")?;
                trailing_padding_byte_count -= 1;
            }
        }

        self.arm7tdmi_register_file.write_register(0, source_address)?;
        self.arm7tdmi_register_file
            .write_register(1, destination_address)
    }

    fn apply_register_ram_reset(
        &mut self,
        reset_flags: u8,
    ) -> Result<(), DolrusError> {
        if GbaIoRegisterBank::register_ram_reset_clears_work_ram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_internal_ram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_GENERAL_PURPOSE_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_palette_ram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_vram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_VRAM_START_ADDRESS, GBA_VRAM_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_oam(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_OAM_START_ADDRESS, GBA_OAM_END_ADDRESS)?;
        }

        if GbaIoRegisterBank::register_ram_reset_resets_serial_state(reset_flags) {
            self.serial_controller = GbaSerialController::new();
        }
        if GbaIoRegisterBank::register_ram_reset_resets_sound_state(reset_flags) {
            self.audio_controller = GbaAudioController::new();
            self.audio_dma_bindings = [None; 2];
            self.arm7tdmi_audio_mmio_replay_overrun = None;
        }
        if GbaIoRegisterBank::register_ram_reset_resets_display_and_system_state(reset_flags) {
            self.dma_controller = GbaDmaController::new();
            self.timer_controller = GbaTimerController::new();
            self.arm7tdmi_game_pak_prefetch_state = None;
        }

        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.apply_register_ram_reset(reset_flags);
            Ok(())
        })?;
        synchronize_arm7tdmi_irq_entry_delay(self)
    }

    fn apply_sqrt(
        &mut self,
        input: u32,
    ) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file
            .write_register(0, evaluate_sqrt(input))
    }
}

fn round_up_cpu_fast_set_transfer_word_count(transfer_word_count: u32) -> Result<u32, DolrusError> {
    if transfer_word_count == 0 {
        return Ok(0);
    }

    let rounded_transfer_word_count = transfer_word_count
        .checked_add(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT - 1)
        .ok_or_else(|| DolrusError::new("gba machine CpuFastSet transfer word count overflowed"))?;
    Ok(rounded_transfer_word_count & !(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT - 1))
}

fn bits_to_i32(value: u32) -> i32 {
    i32::from_le_bytes(value.to_le_bytes())
}

fn evaluate_arc_tan(input: i32) -> (i16, i32, i32) {
    let scratch_r1 = -(input.wrapping_mul(input) >> 14);
    let mut polynomial = ((0x00A9_i32.wrapping_mul(scratch_r1)) >> 14).wrapping_add(0x0390);
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x091C);
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x0FB6);
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x16AA);
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x2081);
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x3651);
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0xA2F9);
    let result = ((input.wrapping_mul(polynomial)) >> 16) as i16;

    (result, scratch_r1, polynomial)
}

fn evaluate_arc_tan2(
    x: i32,
    y: i32,
    scratch_r1: &mut i32,
) -> u16 {
    if y == 0 {
        return if x >= 0 { 0 } else { 0x8000 };
    }

    if x == 0 {
        return if y >= 0 { 0x4000 } else { 0xC000 };
    }

    if y >= 0 {
        if x >= 0 {
            if x >= y {
                let (result, next_r1, _) = evaluate_arc_tan(((y << 14) / x) as i32);
                *scratch_r1 = next_r1;
                return result as u16;
            }
        } else if x.wrapping_neg() >= y {
            let (result, next_r1, _) = evaluate_arc_tan(((y << 14) / x) as i32);
            *scratch_r1 = next_r1;
            return (result as u16).wrapping_add(0x8000);
        }

        let (result, next_r1, _) = evaluate_arc_tan(((x << 14) / y) as i32);
        *scratch_r1 = next_r1;
        return 0x4000u16.wrapping_sub(result as u16);
    }

    if x <= 0 {
        if x.wrapping_neg() > y.wrapping_neg() {
            let (result, next_r1, _) = evaluate_arc_tan(((y << 14) / x) as i32);
            *scratch_r1 = next_r1;
            return (result as u16).wrapping_add(0x8000);
        }
    } else if x >= y.wrapping_neg() {
        let (result, next_r1, _) = evaluate_arc_tan(((y << 14) / x) as i32);
        *scratch_r1 = next_r1;
        return (result as u16).wrapping_add(0x10000u32 as u16);
    }

    let (result, next_r1, _) = evaluate_arc_tan(((x << 14) / y) as i32);
    *scratch_r1 = next_r1;
    0xC000u16.wrapping_sub(result as u16)
}

fn evaluate_sqrt(input: u32) -> u32 {
    if input == 0 {
        return 0;
    }

    let mut upper = input;
    let mut bound = 1u32;
    while bound < upper {
        upper >>= 1;
        bound <<= 1;
    }

    loop {
        upper = input;
        let mut accum = 0u32;
        let mut lower = bound;
        loop {
            let previous_lower = lower;
            if lower <= (upper >> 1) {
                lower <<= 1;
            }
            if previous_lower >= (upper >> 1) {
                break;
            }
        }
        loop {
            accum <<= 1;
            if upper >= lower {
                accum = accum.wrapping_add(1);
                upper = upper.wrapping_sub(lower);
            }
            if lower == bound {
                break;
            }
            lower >>= 1;
        }
        let previous_bound = bound;
        bound = bound.wrapping_add(accum) >> 1;
        if bound >= previous_bound {
            return previous_bound;
        }
    }
}

fn checked_transfer_address(
    base_address: u32,
    byte_offset: u32,
    address_label: &str,
) -> Result<u32, DolrusError> {
    base_address
        .checked_add(byte_offset)
        .ok_or_else(|| DolrusError::new(format!("gba machine {address_label} overflowed during HLE software interrupt execution")))
}

fn bit_unpack_mask(width: u32) -> Result<u32, DolrusError> {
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

fn validate_bit_unpack_width(
    width: u32,
    width_label: &str,
) -> Result<(), DolrusError> {
    match width {
        1 | 2 | 4 | 8 => Ok(()),
        16 | 32 if width_label == "destination" => Ok(()),
        _ => Err(DolrusError::new(format!("gba machine BitUnPack {width_label} width {width} is unsupported"))),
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

fn read_little_endian_halfword(
    memory_map: &GbaMemoryMap,
    address: u32,
) -> Result<u16, DolrusError> {
    let low_byte = u16::from(memory_map.read_u8(address)?);
    let high_byte = u16::from(memory_map.read_u8(checked_transfer_address(address, 1, "HLE halfword read")?)?);
    Ok(low_byte | (high_byte << 8))
}

fn read_little_endian_word(
    memory_map: &GbaMemoryMap,
    address: u32,
) -> Result<u32, DolrusError> {
    let byte_0 = u32::from(memory_map.read_u8(address)?);
    let byte_1 = u32::from(memory_map.read_u8(checked_transfer_address(address, 1, "HLE word read")?)?);
    let byte_2 = u32::from(memory_map.read_u8(checked_transfer_address(address, 2, "HLE word read")?)?);
    let byte_3 = u32::from(memory_map.read_u8(checked_transfer_address(address, 3, "HLE word read")?)?);
    Ok(byte_0 | (byte_1 << 8) | (byte_2 << 16) | (byte_3 << 24))
}

fn signed_fixed_point_halfword_to_f32(value: u16) -> f32 {
    f32::from(i16::from_le_bytes(value.to_le_bytes())) / 256.0
}

fn signed_fixed_point_word_to_f32(value: u32) -> f32 {
    i32::from_le_bytes(value.to_le_bytes()) as f32 / 256.0
}

fn signed_halfword_to_f32(value: u16) -> f32 {
    f32::from(i16::from_le_bytes(value.to_le_bytes()))
}

fn store_signed_halfword(
    memory_map: &mut GbaMemoryMap,
    address: u32,
    value: i16,
) -> Result<(), DolrusError> {
    memory_map.store(address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value as u16))
}

fn store_signed_word(
    memory_map: &mut GbaMemoryMap,
    address: u32,
    value: i32,
) -> Result<(), DolrusError> {
    memory_map.store(address, Arm7tdmiMemoryAccessWidth::Word, value as u32)
}

fn read_decompressed_byte(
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

fn write_decompressed_byte(
    memory_map: &mut GbaMemoryMap,
    address: u32,
    destination_access_width: Arm7tdmiMemoryAccessWidth,
    byte_value: u8,
    pending_halfword_low_byte: &mut Option<u8>,
) -> Result<(), DolrusError> {
    if destination_access_width == Arm7tdmiMemoryAccessWidth::Byte {
        return memory_map.write_u8(address, byte_value);
    }

    if address & 0x1 == 0 {
        *pending_halfword_low_byte = Some(byte_value);
        return Ok(());
    }

    let halfword_value = u16::from(pending_halfword_low_byte.take().unwrap_or(0)) | (u16::from(byte_value) << 8);
    memory_map.store(address & !0x1, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(halfword_value))
}

fn clear_memory_range(
    memory_map: &mut GbaMemoryMap,
    start_address: u32,
    end_address: u32,
) -> Result<(), DolrusError> {
    for address in start_address..end_address {
        memory_map.write_u8(address, 0)?;
    }

    Ok(())
}
