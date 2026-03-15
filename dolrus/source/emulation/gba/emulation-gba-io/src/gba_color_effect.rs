const GBA_BLEND_CONTROL_EFFECT_MASK: u16 = 0x00C0;
const GBA_BLEND_ALPHA_TARGET_1_MASK: u16 = 0x001F;
const GBA_BLEND_ALPHA_TARGET_2_MASK: u16 = 0x1F00;
const GBA_BLEND_COEFFICIENT_LIMIT: u8 = 0x10;
const GBA_BRIGHTNESS_COEFFICIENT_MASK: u16 = 0x001F;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaBlendEffect {
    None,
    Alpha,
    Brighten,
    Darken,
}

impl GbaBlendEffect {
    const fn from_raw_bits(raw_bits: u16) -> Self {
        match raw_bits & 0x3 {
            0 => Self::None,
            1 => Self::Alpha,
            2 => Self::Brighten,
            _ => Self::Darken,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaColorEffectTarget {
    Background0,
    Background1,
    Background2,
    Background3,
    Object,
    Backdrop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaBlendControl {
    raw_value: u16,
}

impl GbaBlendControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn effect(self) -> GbaBlendEffect {
        GbaBlendEffect::from_raw_bits((self.raw_value & GBA_BLEND_CONTROL_EFFECT_MASK) >> 6)
    }

    pub const fn target_1_enabled(
        self,
        target: GbaColorEffectTarget,
    ) -> bool {
        let target_mask = match target {
            GbaColorEffectTarget::Background0 => 0x0001,
            GbaColorEffectTarget::Background1 => 0x0002,
            GbaColorEffectTarget::Background2 => 0x0004,
            GbaColorEffectTarget::Background3 => 0x0008,
            GbaColorEffectTarget::Object => 0x0010,
            GbaColorEffectTarget::Backdrop => 0x0020,
        };

        (self.raw_value & target_mask) != 0
    }

    pub const fn target_2_enabled(
        self,
        target: GbaColorEffectTarget,
    ) -> bool {
        let target_mask = match target {
            GbaColorEffectTarget::Background0 => 0x0100,
            GbaColorEffectTarget::Background1 => 0x0200,
            GbaColorEffectTarget::Background2 => 0x0400,
            GbaColorEffectTarget::Background3 => 0x0800,
            GbaColorEffectTarget::Object => 0x1000,
            GbaColorEffectTarget::Backdrop => 0x2000,
        };

        (self.raw_value & target_mask) != 0
    }
}

impl From<u16> for GbaBlendControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaBlendAlphaCoefficients {
    raw_value: u16,
}

impl GbaBlendAlphaCoefficients {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn target_1_coefficient_raw(self) -> u8 {
        (self.raw_value & GBA_BLEND_ALPHA_TARGET_1_MASK) as u8
    }

    pub const fn target_2_coefficient_raw(self) -> u8 {
        ((self.raw_value & GBA_BLEND_ALPHA_TARGET_2_MASK) >> 8) as u8
    }

    pub const fn target_1_coefficient(self) -> u8 {
        clamp_blend_coefficient(self.target_1_coefficient_raw())
    }

    pub const fn target_2_coefficient(self) -> u8 {
        clamp_blend_coefficient(self.target_2_coefficient_raw())
    }
}

impl From<u16> for GbaBlendAlphaCoefficients {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaBrightnessCoefficient {
    raw_value: u16,
}

impl GbaBrightnessCoefficient {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn raw_coefficient(self) -> u8 {
        (self.raw_value & GBA_BRIGHTNESS_COEFFICIENT_MASK) as u8
    }

    pub const fn effective_coefficient(self) -> u8 {
        clamp_blend_coefficient(self.raw_coefficient())
    }
}

impl From<u16> for GbaBrightnessCoefficient {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

const fn clamp_blend_coefficient(raw_coefficient: u8) -> u8 {
    if raw_coefficient > GBA_BLEND_COEFFICIENT_LIMIT {
        GBA_BLEND_COEFFICIENT_LIMIT
    } else {
        raw_coefficient
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaBlendAlphaCoefficients, GbaBlendControl, GbaBlendEffect, GbaBrightnessCoefficient, GbaColorEffectTarget};

    #[test]
    fn decodes_blend_control_targets_and_effects_used_by_future_ppu_work() {
        let blend_control = GbaBlendControl::new(0x2145);

        assert_eq!(blend_control.raw_value(), 0x2145);
        assert_eq!(blend_control.effect(), GbaBlendEffect::Alpha);
        assert!(blend_control.target_1_enabled(GbaColorEffectTarget::Background0));
        assert!(blend_control.target_1_enabled(GbaColorEffectTarget::Background2));
        assert!(!blend_control.target_1_enabled(GbaColorEffectTarget::Object));
        assert!(blend_control.target_2_enabled(GbaColorEffectTarget::Background0));
        assert!(blend_control.target_2_enabled(GbaColorEffectTarget::Backdrop));
        assert!(!blend_control.target_2_enabled(GbaColorEffectTarget::Background3));
    }

    #[test]
    fn clamps_effective_color_effect_coefficients_to_the_hardware_limit() {
        let blend_alpha = GbaBlendAlphaCoefficients::new(0x1F1F);
        let brightness = GbaBrightnessCoefficient::new(0x001F);

        assert_eq!(blend_alpha.raw_value(), 0x1F1F);
        assert_eq!(blend_alpha.target_1_coefficient_raw(), 0x1F);
        assert_eq!(blend_alpha.target_2_coefficient_raw(), 0x1F);
        assert_eq!(blend_alpha.target_1_coefficient(), 0x10);
        assert_eq!(blend_alpha.target_2_coefficient(), 0x10);

        assert_eq!(brightness.raw_value(), 0x001F);
        assert_eq!(brightness.raw_coefficient(), 0x1F);
        assert_eq!(brightness.effective_coefficient(), 0x10);
    }
}
