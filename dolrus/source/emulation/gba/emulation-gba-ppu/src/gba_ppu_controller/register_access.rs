use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_MOSAIC_OFFSET,
    GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis,
    GbaAffineBackgroundReferenceHalfword, GbaAffineBackgroundReferencePoint, GbaBackgroundControl, GbaBackgroundId, GbaBackgroundOffset,
    GbaBackgroundOffsetAxis, GbaBlendAlphaCoefficients, GbaBlendControl, GbaBrightnessCoefficient, GbaDisplayControl, GbaIoRegisterBank, GbaMosaicControl,
    GbaWindowAxis, GbaWindowBounds, GbaWindowControl, GbaWindowControlRegion, GbaWindowId,
};

use super::GbaPpuController;

impl GbaPpuController {
    pub fn read_background_control(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaBackgroundId,
    ) -> Result<GbaBackgroundControl, DolrusError> {
        Ok(register_bank.background_control_register(background_id))
    }

    pub fn read_background_offset(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaBackgroundId,
        axis: GbaBackgroundOffsetAxis,
    ) -> Result<GbaBackgroundOffset, DolrusError> {
        Ok(register_bank.background_offset_register(background_id, axis))
    }

    pub fn read_affine_background_parameter(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        component: GbaAffineBackgroundParameterComponent,
    ) -> Result<GbaAffineBackgroundParameter, DolrusError> {
        Ok(register_bank.affine_background_parameter_register(background_id, component))
    }

    pub fn read_affine_background_reference(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        axis: GbaAffineBackgroundReferenceAxis,
    ) -> Result<GbaAffineBackgroundReferencePoint, DolrusError> {
        Ok(register_bank.affine_background_reference_register(background_id, axis))
    }

    pub fn read_window_bounds(
        &self,
        register_bank: &GbaIoRegisterBank,
        window_id: GbaWindowId,
        axis: GbaWindowAxis,
    ) -> Result<GbaWindowBounds, DolrusError> {
        Ok(register_bank.window_bounds_register(window_id, axis))
    }

    pub fn read_window_control(
        &self,
        register_bank: &GbaIoRegisterBank,
        region: GbaWindowControlRegion,
    ) -> Result<GbaWindowControl, DolrusError> {
        Ok(register_bank.window_control_register(region))
    }

    pub fn read_mosaic_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaMosaicControl, DolrusError> {
        Ok(register_bank.mosaic_control_register())
    }

    pub fn read_blend_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaBlendControl, DolrusError> {
        Ok(register_bank.blend_control_register())
    }

    pub fn read_blend_alpha_coefficients(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaBlendAlphaCoefficients, DolrusError> {
        Ok(register_bank.blend_alpha_coefficients_register())
    }

    pub fn read_brightness_coefficient(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaBrightnessCoefficient, DolrusError> {
        Ok(register_bank.brightness_coefficient_register())
    }

    pub fn read_display_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaDisplayControl, DolrusError> {
        Ok(register_bank.display_control_register())
    }

    pub fn write_display_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        display_control_value: u16,
    ) -> Result<GbaDisplayControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), display_control_value)?;
        self.read_display_control(register_bank)
    }

    pub fn write_background_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaBackgroundId,
        background_control_value: u16,
    ) -> Result<GbaBackgroundControl, DolrusError> {
        register_bank.write_halfword(u32::from(background_id.control_register_offset()), background_control_value)?;
        self.read_background_control(register_bank, background_id)
    }

    pub fn write_background_offset(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaBackgroundId,
        axis: GbaBackgroundOffsetAxis,
        background_offset_value: u16,
    ) -> Result<GbaBackgroundOffset, DolrusError> {
        register_bank.write_halfword(u32::from(background_id.offset_register_offset(axis)), background_offset_value)?;
        self.read_background_offset(register_bank, background_id, axis)
    }

    pub fn write_affine_background_parameter(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        component: GbaAffineBackgroundParameterComponent,
        affine_parameter_value: u16,
    ) -> Result<GbaAffineBackgroundParameter, DolrusError> {
        register_bank.write_halfword(u32::from(background_id.parameter_register_offset(component)), affine_parameter_value)?;
        self.read_affine_background_parameter(register_bank, background_id, component)
    }

    pub fn write_affine_background_reference_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        axis: GbaAffineBackgroundReferenceAxis,
        halfword: GbaAffineBackgroundReferenceHalfword,
        affine_reference_halfword_value: u16,
    ) -> Result<GbaAffineBackgroundReferencePoint, DolrusError> {
        register_bank.write_halfword(
            u32::from(background_id.reference_register_offset(axis, halfword)),
            affine_reference_halfword_value,
        )?;
        self.reload_affine_background_state(register_bank, background_id);
        self.read_affine_background_reference(register_bank, background_id, axis)
    }

    pub fn write_window_bounds(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        window_id: GbaWindowId,
        axis: GbaWindowAxis,
        bounds_value: u16,
    ) -> Result<GbaWindowBounds, DolrusError> {
        register_bank.write_halfword(u32::from(window_id.bounds_register_offset(axis)), bounds_value)?;
        self.read_window_bounds(register_bank, window_id, axis)
    }

    pub fn write_window_control_register(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        window_control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(register_offset), window_control_value)?;
        register_bank.read_halfword(u32::from(register_offset))
    }

    pub fn write_mosaic_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        mosaic_value: u16,
    ) -> Result<GbaMosaicControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_MOSAIC_OFFSET), mosaic_value)?;
        self.read_mosaic_control(register_bank)
    }

    pub fn write_blend_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        blend_control_value: u16,
    ) -> Result<GbaBlendControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_BLDCNT_OFFSET), blend_control_value)?;
        self.read_blend_control(register_bank)
    }

    pub fn write_blend_alpha_coefficients(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        blend_alpha_value: u16,
    ) -> Result<GbaBlendAlphaCoefficients, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_BLDALPHA_OFFSET), blend_alpha_value)?;
        self.read_blend_alpha_coefficients(register_bank)
    }

    pub fn write_brightness_coefficient(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        brightness_value: u16,
    ) -> Result<GbaBrightnessCoefficient, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_BLDY_OFFSET), brightness_value)?;
        self.read_brightness_coefficient(register_bank)
    }
}
