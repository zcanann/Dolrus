use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG0VOFS_OFFSET, GBA_IO_REGISTER_BG1CNT_OFFSET,
    GBA_IO_REGISTER_BG1HOFS_OFFSET, GBA_IO_REGISTER_BG1VOFS_OFFSET, GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG2HOFS_OFFSET,
    GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG2PC_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_REGISTER_BG2VOFS_OFFSET,
    GBA_IO_REGISTER_BG2X_HI_OFFSET, GBA_IO_REGISTER_BG2X_LO_OFFSET, GBA_IO_REGISTER_BG2Y_HI_OFFSET, GBA_IO_REGISTER_BG2Y_LO_OFFSET,
    GBA_IO_REGISTER_BG3CNT_OFFSET, GBA_IO_REGISTER_BG3HOFS_OFFSET, GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PB_OFFSET, GBA_IO_REGISTER_BG3PC_OFFSET,
    GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_REGISTER_BG3VOFS_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET, GBA_IO_REGISTER_BG3X_LO_OFFSET,
    GBA_IO_REGISTER_BG3Y_HI_OFFSET, GBA_IO_REGISTER_BG3Y_LO_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET,
    GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_MOSAIC_OFFSET, GBA_IO_REGISTER_WIN0H_OFFSET,
    GBA_IO_REGISTER_WIN0V_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WIN1V_OFFSET, GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET,
    GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaAffineBackgroundReferenceHalfword, GbaBackgroundId,
    GbaBackgroundOffsetAxis, GbaIoRegisterBank, GbaWindowAxis, GbaWindowId,
};

use super::GbaPpuController;

impl GbaPpuController {
    pub fn write_mmio_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<u16, DolrusError> {
        match register_offset {
            GBA_IO_REGISTER_DISPCNT_OFFSET => self
                .write_display_control(register_bank, value)
                .map(|display_control| display_control.raw_value()),
            GBA_IO_REGISTER_BG0CNT_OFFSET => self
                .write_background_control(register_bank, GbaBackgroundId::Background0, value)
                .map(|background_control| background_control.raw_value()),
            GBA_IO_REGISTER_BG1CNT_OFFSET => self
                .write_background_control(register_bank, GbaBackgroundId::Background1, value)
                .map(|background_control| background_control.raw_value()),
            GBA_IO_REGISTER_BG2CNT_OFFSET => self
                .write_background_control(register_bank, GbaBackgroundId::Background2, value)
                .map(|background_control| background_control.raw_value()),
            GBA_IO_REGISTER_BG3CNT_OFFSET => self
                .write_background_control(register_bank, GbaBackgroundId::Background3, value)
                .map(|background_control| background_control.raw_value()),
            GBA_IO_REGISTER_BG0HOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG0VOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Vertical, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG1HOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background1, GbaBackgroundOffsetAxis::Horizontal, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG1VOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background1, GbaBackgroundOffsetAxis::Vertical, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG2HOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Horizontal, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG2VOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Vertical, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG3HOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background3, GbaBackgroundOffsetAxis::Horizontal, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG3VOFS_OFFSET => self
                .write_background_offset(register_bank, GbaBackgroundId::Background3, GbaBackgroundOffsetAxis::Vertical, value)
                .map(|background_offset| background_offset.raw_value()),
            GBA_IO_REGISTER_BG2PA_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundParameterComponent::Pa,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG2PB_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundParameterComponent::Pb,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG2PC_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundParameterComponent::Pc,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG2PD_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundParameterComponent::Pd,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG2X_LO_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::X,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::Low)),
            GBA_IO_REGISTER_BG2X_HI_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::X,
                    GbaAffineBackgroundReferenceHalfword::High,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::High)),
            GBA_IO_REGISTER_BG2Y_LO_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::Y,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::Low)),
            GBA_IO_REGISTER_BG2Y_HI_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::Y,
                    GbaAffineBackgroundReferenceHalfword::High,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::High)),
            GBA_IO_REGISTER_BG3PA_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundParameterComponent::Pa,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG3PB_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundParameterComponent::Pb,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG3PC_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundParameterComponent::Pc,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG3PD_OFFSET => self
                .write_affine_background_parameter(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundParameterComponent::Pd,
                    value,
                )
                .map(|affine_parameter| affine_parameter.raw_value()),
            GBA_IO_REGISTER_BG3X_LO_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundReferenceAxis::X,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::Low)),
            GBA_IO_REGISTER_BG3X_HI_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundReferenceAxis::X,
                    GbaAffineBackgroundReferenceHalfword::High,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::High)),
            GBA_IO_REGISTER_BG3Y_LO_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundReferenceAxis::Y,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::Low)),
            GBA_IO_REGISTER_BG3Y_HI_OFFSET => self
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background3,
                    GbaAffineBackgroundReferenceAxis::Y,
                    GbaAffineBackgroundReferenceHalfword::High,
                    value,
                )
                .map(|reference_point| reference_point.halfword(GbaAffineBackgroundReferenceHalfword::High)),
            GBA_IO_REGISTER_WIN0H_OFFSET => self
                .write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, value)
                .map(|window_bounds| window_bounds.raw_value()),
            GBA_IO_REGISTER_WIN1H_OFFSET => self
                .write_window_bounds(register_bank, GbaWindowId::Window1, GbaWindowAxis::Horizontal, value)
                .map(|window_bounds| window_bounds.raw_value()),
            GBA_IO_REGISTER_WIN0V_OFFSET => self
                .write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, value)
                .map(|window_bounds| window_bounds.raw_value()),
            GBA_IO_REGISTER_WIN1V_OFFSET => self
                .write_window_bounds(register_bank, GbaWindowId::Window1, GbaWindowAxis::Vertical, value)
                .map(|window_bounds| window_bounds.raw_value()),
            GBA_IO_REGISTER_WININ_OFFSET => self.write_window_control_register(register_bank, GBA_IO_REGISTER_WININ_OFFSET, value),
            GBA_IO_REGISTER_WINOUT_OFFSET => self.write_window_control_register(register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, value),
            GBA_IO_REGISTER_MOSAIC_OFFSET => self
                .write_mosaic_control(register_bank, value)
                .map(|mosaic_control| mosaic_control.raw_value()),
            GBA_IO_REGISTER_BLDCNT_OFFSET => self
                .write_blend_control(register_bank, value)
                .map(|blend_control| blend_control.raw_value()),
            GBA_IO_REGISTER_BLDALPHA_OFFSET => self
                .write_blend_alpha_coefficients(register_bank, value)
                .map(|blend_alpha_coefficients| blend_alpha_coefficients.raw_value()),
            GBA_IO_REGISTER_BLDY_OFFSET => self
                .write_brightness_coefficient(register_bank, value)
                .map(|brightness_coefficient| brightness_coefficient.raw_value()),
            GBA_IO_REGISTER_DISPSTAT_OFFSET => self
                .write_display_status(register_bank, value)
                .map(|display_status| display_status.raw_value()),
            _ => Err(DolrusError::new(format!(
                "gba PPU MMIO dispatch does not handle register offset 0x{register_offset:04X}"
            ))),
        }
    }
}
