use core::f32::consts::PI;

use common_errors::DolrusError;

use super::{
    super::GbaMachine,
    memory_access_helpers::{checked_transfer_address, read_little_endian_halfword, read_little_endian_word, store_signed_halfword, store_signed_word},
};

impl GbaMachine {
    pub(super) fn apply_bg_affine_set(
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

    pub(super) fn apply_obj_affine_set(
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
