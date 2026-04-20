use emulation_gba_io::{GbaBlendAlphaCoefficients, GbaBrightnessCoefficient};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct GbaPpuColor {
    raw_value: u16,
}

impl GbaPpuColor {
    #[inline(always)]
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value: raw_value & 0x7FFF }
    }

    #[inline(always)]
    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn red(self) -> u8 {
        (self.raw_value & 0x001F) as u8
    }

    pub const fn green(self) -> u8 {
        ((self.raw_value >> 5) & 0x001F) as u8
    }

    pub const fn blue(self) -> u8 {
        ((self.raw_value >> 10) & 0x001F) as u8
    }

    pub fn brighten(
        self,
        brightness_coefficient: GbaBrightnessCoefficient,
    ) -> Self {
        let coefficient = u16::from(brightness_coefficient.effective_coefficient());

        Self::from_rgb_components(
            brighten_component(self.red(), coefficient),
            brighten_component(self.green(), coefficient),
            brighten_component(self.blue(), coefficient),
        )
    }

    pub fn darken(
        self,
        brightness_coefficient: GbaBrightnessCoefficient,
    ) -> Self {
        let coefficient = u16::from(brightness_coefficient.effective_coefficient());

        Self::from_rgb_components(
            darken_component(self.red(), coefficient),
            darken_component(self.green(), coefficient),
            darken_component(self.blue(), coefficient),
        )
    }

    pub fn alpha_blend(
        self,
        top_color: Self,
        blend_alpha_coefficients: GbaBlendAlphaCoefficients,
    ) -> Self {
        let target_1_coefficient = u16::from(blend_alpha_coefficients.target_1_coefficient());
        let target_2_coefficient = u16::from(blend_alpha_coefficients.target_2_coefficient());

        Self::from_rgb_components(
            blend_component(self.red(), target_2_coefficient, top_color.red(), target_1_coefficient),
            blend_component(self.green(), target_2_coefficient, top_color.green(), target_1_coefficient),
            blend_component(self.blue(), target_2_coefficient, top_color.blue(), target_1_coefficient),
        )
    }

    const fn from_rgb_components(
        red: u8,
        green: u8,
        blue: u8,
    ) -> Self {
        Self {
            raw_value: u16::from_le_bytes([red, 0]) & 0x001F
                | ((u16::from_le_bytes([green, 0]) & 0x001F) << 5)
                | ((u16::from_le_bytes([blue, 0]) & 0x001F) << 10),
        }
    }
}

impl From<u16> for GbaPpuColor {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

fn brighten_component(
    component: u8,
    coefficient: u16,
) -> u8 {
    let component = u16::from(component);
    (component + (((0x1F - component) * coefficient) / 16)) as u8
}

fn darken_component(
    component: u8,
    coefficient: u16,
) -> u8 {
    let component = u16::from(component);
    (component - ((component * coefficient) / 16)) as u8
}

fn blend_component(
    lower_color_component: u8,
    lower_color_coefficient: u16,
    top_color_component: u8,
    top_color_coefficient: u16,
) -> u8 {
    let mixed_component = ((u16::from(lower_color_component) * lower_color_coefficient) + (u16::from(top_color_component) * top_color_coefficient)) / 16;

    mixed_component.min(0x1F) as u8
}
