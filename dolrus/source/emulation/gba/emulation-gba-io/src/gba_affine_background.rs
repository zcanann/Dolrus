use crate::{
    GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG2PC_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_REGISTER_BG2X_HI_OFFSET,
    GBA_IO_REGISTER_BG2X_LO_OFFSET, GBA_IO_REGISTER_BG2Y_HI_OFFSET, GBA_IO_REGISTER_BG2Y_LO_OFFSET, GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PB_OFFSET,
    GBA_IO_REGISTER_BG3PC_OFFSET, GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET, GBA_IO_REGISTER_BG3X_LO_OFFSET, GBA_IO_REGISTER_BG3Y_HI_OFFSET,
    GBA_IO_REGISTER_BG3Y_LO_OFFSET,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaAffineBackgroundId {
    Background2,
    Background3,
}

impl GbaAffineBackgroundId {
    pub const fn parameter_register_offset(
        self,
        component: GbaAffineBackgroundParameterComponent,
    ) -> u16 {
        match (self, component) {
            (Self::Background2, GbaAffineBackgroundParameterComponent::Pa) => GBA_IO_REGISTER_BG2PA_OFFSET,
            (Self::Background2, GbaAffineBackgroundParameterComponent::Pb) => GBA_IO_REGISTER_BG2PB_OFFSET,
            (Self::Background2, GbaAffineBackgroundParameterComponent::Pc) => GBA_IO_REGISTER_BG2PC_OFFSET,
            (Self::Background2, GbaAffineBackgroundParameterComponent::Pd) => GBA_IO_REGISTER_BG2PD_OFFSET,
            (Self::Background3, GbaAffineBackgroundParameterComponent::Pa) => GBA_IO_REGISTER_BG3PA_OFFSET,
            (Self::Background3, GbaAffineBackgroundParameterComponent::Pb) => GBA_IO_REGISTER_BG3PB_OFFSET,
            (Self::Background3, GbaAffineBackgroundParameterComponent::Pc) => GBA_IO_REGISTER_BG3PC_OFFSET,
            (Self::Background3, GbaAffineBackgroundParameterComponent::Pd) => GBA_IO_REGISTER_BG3PD_OFFSET,
        }
    }

    pub const fn from_parameter_register_offset(register_offset: u16) -> Option<(Self, GbaAffineBackgroundParameterComponent)> {
        match register_offset {
            GBA_IO_REGISTER_BG2PA_OFFSET => Some((Self::Background2, GbaAffineBackgroundParameterComponent::Pa)),
            GBA_IO_REGISTER_BG2PB_OFFSET => Some((Self::Background2, GbaAffineBackgroundParameterComponent::Pb)),
            GBA_IO_REGISTER_BG2PC_OFFSET => Some((Self::Background2, GbaAffineBackgroundParameterComponent::Pc)),
            GBA_IO_REGISTER_BG2PD_OFFSET => Some((Self::Background2, GbaAffineBackgroundParameterComponent::Pd)),
            GBA_IO_REGISTER_BG3PA_OFFSET => Some((Self::Background3, GbaAffineBackgroundParameterComponent::Pa)),
            GBA_IO_REGISTER_BG3PB_OFFSET => Some((Self::Background3, GbaAffineBackgroundParameterComponent::Pb)),
            GBA_IO_REGISTER_BG3PC_OFFSET => Some((Self::Background3, GbaAffineBackgroundParameterComponent::Pc)),
            GBA_IO_REGISTER_BG3PD_OFFSET => Some((Self::Background3, GbaAffineBackgroundParameterComponent::Pd)),
            _ => None,
        }
    }

    pub const fn reference_register_offset(
        self,
        axis: GbaAffineBackgroundReferenceAxis,
        halfword: GbaAffineBackgroundReferenceHalfword,
    ) -> u16 {
        match (self, axis, halfword) {
            (Self::Background2, GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::Low) => GBA_IO_REGISTER_BG2X_LO_OFFSET,
            (Self::Background2, GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::High) => GBA_IO_REGISTER_BG2X_HI_OFFSET,
            (Self::Background2, GbaAffineBackgroundReferenceAxis::Y, GbaAffineBackgroundReferenceHalfword::Low) => GBA_IO_REGISTER_BG2Y_LO_OFFSET,
            (Self::Background2, GbaAffineBackgroundReferenceAxis::Y, GbaAffineBackgroundReferenceHalfword::High) => GBA_IO_REGISTER_BG2Y_HI_OFFSET,
            (Self::Background3, GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::Low) => GBA_IO_REGISTER_BG3X_LO_OFFSET,
            (Self::Background3, GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::High) => GBA_IO_REGISTER_BG3X_HI_OFFSET,
            (Self::Background3, GbaAffineBackgroundReferenceAxis::Y, GbaAffineBackgroundReferenceHalfword::Low) => GBA_IO_REGISTER_BG3Y_LO_OFFSET,
            (Self::Background3, GbaAffineBackgroundReferenceAxis::Y, GbaAffineBackgroundReferenceHalfword::High) => GBA_IO_REGISTER_BG3Y_HI_OFFSET,
        }
    }

    pub const fn from_reference_register_offset(
        register_offset: u16
    ) -> Option<(Self, GbaAffineBackgroundReferenceAxis, GbaAffineBackgroundReferenceHalfword)> {
        match register_offset {
            GBA_IO_REGISTER_BG2X_LO_OFFSET => Some((
                Self::Background2,
                GbaAffineBackgroundReferenceAxis::X,
                GbaAffineBackgroundReferenceHalfword::Low,
            )),
            GBA_IO_REGISTER_BG2X_HI_OFFSET => Some((
                Self::Background2,
                GbaAffineBackgroundReferenceAxis::X,
                GbaAffineBackgroundReferenceHalfword::High,
            )),
            GBA_IO_REGISTER_BG2Y_LO_OFFSET => Some((
                Self::Background2,
                GbaAffineBackgroundReferenceAxis::Y,
                GbaAffineBackgroundReferenceHalfword::Low,
            )),
            GBA_IO_REGISTER_BG2Y_HI_OFFSET => Some((
                Self::Background2,
                GbaAffineBackgroundReferenceAxis::Y,
                GbaAffineBackgroundReferenceHalfword::High,
            )),
            GBA_IO_REGISTER_BG3X_LO_OFFSET => Some((
                Self::Background3,
                GbaAffineBackgroundReferenceAxis::X,
                GbaAffineBackgroundReferenceHalfword::Low,
            )),
            GBA_IO_REGISTER_BG3X_HI_OFFSET => Some((
                Self::Background3,
                GbaAffineBackgroundReferenceAxis::X,
                GbaAffineBackgroundReferenceHalfword::High,
            )),
            GBA_IO_REGISTER_BG3Y_LO_OFFSET => Some((
                Self::Background3,
                GbaAffineBackgroundReferenceAxis::Y,
                GbaAffineBackgroundReferenceHalfword::Low,
            )),
            GBA_IO_REGISTER_BG3Y_HI_OFFSET => Some((
                Self::Background3,
                GbaAffineBackgroundReferenceAxis::Y,
                GbaAffineBackgroundReferenceHalfword::High,
            )),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaAffineBackgroundParameterComponent {
    Pa,
    Pb,
    Pc,
    Pd,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaAffineBackgroundParameter {
    raw_value: u16,
}

impl GbaAffineBackgroundParameter {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn signed_value(self) -> i16 {
        self.raw_value as i16
    }
}

impl From<u16> for GbaAffineBackgroundParameter {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaAffineBackgroundReferenceAxis {
    X,
    Y,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaAffineBackgroundReferenceHalfword {
    Low,
    High,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaAffineBackgroundReferencePoint {
    raw_register_value: u32,
}

impl GbaAffineBackgroundReferencePoint {
    pub const fn new(raw_register_value: u32) -> Self {
        Self { raw_register_value }
    }

    pub const fn raw_register_value(self) -> u32 {
        self.raw_register_value
    }

    pub const fn low_halfword(self) -> u16 {
        self.raw_register_value as u16
    }

    pub const fn high_halfword(self) -> u16 {
        (self.raw_register_value >> 16) as u16
    }

    pub const fn halfword(
        self,
        halfword: GbaAffineBackgroundReferenceHalfword,
    ) -> u16 {
        match halfword {
            GbaAffineBackgroundReferenceHalfword::Low => self.low_halfword(),
            GbaAffineBackgroundReferenceHalfword::High => self.high_halfword(),
        }
    }

    pub const fn sign_extended_value(self) -> i32 {
        ((self.raw_register_value << 4) as i32) >> 4
    }
}

impl From<u32> for GbaAffineBackgroundReferencePoint {
    fn from(raw_register_value: u32) -> Self {
        Self::new(raw_register_value)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis,
        GbaAffineBackgroundReferenceHalfword, GbaAffineBackgroundReferencePoint,
    };
    use crate::{
        GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2X_HI_OFFSET, GBA_IO_REGISTER_BG2X_LO_OFFSET, GBA_IO_REGISTER_BG3PD_OFFSET,
        GBA_IO_REGISTER_BG3Y_HI_OFFSET, GBA_IO_REGISTER_BG3Y_LO_OFFSET,
    };

    #[test]
    fn maps_affine_background_parameter_registers_across_components() {
        assert_eq!(
            GbaAffineBackgroundId::Background2.parameter_register_offset(GbaAffineBackgroundParameterComponent::Pa),
            GBA_IO_REGISTER_BG2PA_OFFSET
        );
        assert_eq!(
            GbaAffineBackgroundId::Background3.parameter_register_offset(GbaAffineBackgroundParameterComponent::Pd),
            GBA_IO_REGISTER_BG3PD_OFFSET
        );
        assert_eq!(
            GbaAffineBackgroundId::from_parameter_register_offset(GBA_IO_REGISTER_BG2PA_OFFSET),
            Some((GbaAffineBackgroundId::Background2, GbaAffineBackgroundParameterComponent::Pa))
        );
        assert_eq!(
            GbaAffineBackgroundId::from_parameter_register_offset(GBA_IO_REGISTER_BG3PD_OFFSET),
            Some((GbaAffineBackgroundId::Background3, GbaAffineBackgroundParameterComponent::Pd))
        );
        assert_eq!(GbaAffineBackgroundId::from_parameter_register_offset(0x001E), None);
    }

    #[test]
    fn maps_affine_background_reference_registers_across_axes_and_halfwords() {
        assert_eq!(
            GbaAffineBackgroundId::Background2.reference_register_offset(GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::Low,),
            GBA_IO_REGISTER_BG2X_LO_OFFSET
        );
        assert_eq!(
            GbaAffineBackgroundId::Background2.reference_register_offset(GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::High,),
            GBA_IO_REGISTER_BG2X_HI_OFFSET
        );
        assert_eq!(
            GbaAffineBackgroundId::Background3.reference_register_offset(GbaAffineBackgroundReferenceAxis::Y, GbaAffineBackgroundReferenceHalfword::Low,),
            GBA_IO_REGISTER_BG3Y_LO_OFFSET
        );
        assert_eq!(
            GbaAffineBackgroundId::Background3.reference_register_offset(GbaAffineBackgroundReferenceAxis::Y, GbaAffineBackgroundReferenceHalfword::High,),
            GBA_IO_REGISTER_BG3Y_HI_OFFSET
        );
        assert_eq!(
            GbaAffineBackgroundId::from_reference_register_offset(GBA_IO_REGISTER_BG2X_LO_OFFSET),
            Some((
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::X,
                GbaAffineBackgroundReferenceHalfword::Low,
            ))
        );
        assert_eq!(
            GbaAffineBackgroundId::from_reference_register_offset(GBA_IO_REGISTER_BG3Y_HI_OFFSET),
            Some((
                GbaAffineBackgroundId::Background3,
                GbaAffineBackgroundReferenceAxis::Y,
                GbaAffineBackgroundReferenceHalfword::High,
            ))
        );
        assert_eq!(GbaAffineBackgroundId::from_reference_register_offset(0x0040), None);
    }

    #[test]
    fn decodes_signed_affine_background_fields_needed_by_future_ppu_work() {
        let affine_parameter = GbaAffineBackgroundParameter::new(0xFF80);
        let reference_point = GbaAffineBackgroundReferencePoint::new(0x8ABC_4567);

        assert_eq!(affine_parameter.raw_value(), 0xFF80);
        assert_eq!(affine_parameter.signed_value(), -128);
        assert_eq!(reference_point.raw_register_value(), 0x8ABC_4567);
        assert_eq!(reference_point.low_halfword(), 0x4567);
        assert_eq!(reference_point.high_halfword(), 0x8ABC);
        assert_eq!(reference_point.halfword(GbaAffineBackgroundReferenceHalfword::Low), 0x4567);
        assert_eq!(reference_point.halfword(GbaAffineBackgroundReferenceHalfword::High), 0x8ABC);
        assert_eq!(reference_point.sign_extended_value(), 0xFABC_4567u32 as i32);
    }
}
