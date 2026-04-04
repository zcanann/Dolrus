use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

use super::{
    super::GbaMachine,
    GBA_CPU_SET_R3_CLOBBER_VALUE,
    memory_access_helpers::{bit_unpack_mask, checked_transfer_address, read_little_endian_halfword, read_little_endian_word},
};

const GBA_BIT_UNPACK_APPLY_TO_ZERO_FLAG: u32 = 0x8000_0000;
const GBA_BIT_UNPACK_BIAS_VALUE_MASK: u32 = 0x7FFF_FFFF;
const GBA_CPU_SET_FILL_CONTROL_MASK: u32 = 0x0100_0000;
const GBA_CPU_SET_WORD_TRANSFER_CONTROL_MASK: u32 = 0x0400_0000;
const GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK: u32 = 0x000F_FFFF;
const GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT: u32 = 8;

impl GbaMachine {
    pub(super) fn apply_cpu_fast_set(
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

    pub(super) fn apply_bit_unpack(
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

    pub(super) fn apply_cpu_set(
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
