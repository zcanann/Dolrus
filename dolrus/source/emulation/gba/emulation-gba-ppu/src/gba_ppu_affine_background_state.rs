use emulation_gba_io::{
    GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis,
    GbaAffineBackgroundReferencePoint, GbaIoRegisterBank,
};

const GBA_PPU_AFFINE_REFERENCE_MASK: u32 = 0x0FFF_FFFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuAffineBackgroundState {
    current_x_reference: GbaAffineBackgroundReferencePoint,
    current_y_reference: GbaAffineBackgroundReferencePoint,
}

impl GbaPpuAffineBackgroundState {
    pub(crate) const fn new() -> Self {
        Self {
            current_x_reference: GbaAffineBackgroundReferencePoint::new(0),
            current_y_reference: GbaAffineBackgroundReferencePoint::new(0),
        }
    }

    pub(crate) fn from_register_bank(
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
    ) -> Self {
        Self {
            current_x_reference: register_bank.affine_background_reference_register(background_id, GbaAffineBackgroundReferenceAxis::X),
            current_y_reference: register_bank.affine_background_reference_register(background_id, GbaAffineBackgroundReferenceAxis::Y),
        }
    }

    pub(crate) fn reload_from_register_bank(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
    ) {
        *self = Self::from_register_bank(register_bank, background_id);
    }

    pub(crate) fn advance_to_next_scanline(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
    ) {
        self.current_x_reference = advance_reference_point(
            self.current_x_reference,
            register_bank.affine_background_parameter_register(background_id, GbaAffineBackgroundParameterComponent::Pb),
        );
        self.current_y_reference = advance_reference_point(
            self.current_y_reference,
            register_bank.affine_background_parameter_register(background_id, GbaAffineBackgroundParameterComponent::Pd),
        );
    }

    pub(crate) const fn current_reference(
        self,
        axis: GbaAffineBackgroundReferenceAxis,
    ) -> GbaAffineBackgroundReferencePoint {
        match axis {
            GbaAffineBackgroundReferenceAxis::X => self.current_x_reference,
            GbaAffineBackgroundReferenceAxis::Y => self.current_y_reference,
        }
    }
}

impl Default for GbaPpuAffineBackgroundState {
    fn default() -> Self {
        Self::new()
    }
}

fn advance_reference_point(
    current_reference: GbaAffineBackgroundReferencePoint,
    delta: GbaAffineBackgroundParameter,
) -> GbaAffineBackgroundReferencePoint {
    let next_reference = current_reference
        .sign_extended_value()
        .wrapping_add(i32::from(delta.signed_value()));

    GbaAffineBackgroundReferencePoint::new((next_reference as u32) & GBA_PPU_AFFINE_REFERENCE_MASK)
}
