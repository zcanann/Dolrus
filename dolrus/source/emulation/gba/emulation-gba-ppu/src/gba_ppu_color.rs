use emulation_gba_io::{GbaBlendAlphaCoefficients, GbaBrightnessCoefficient};
use std::simd::Simd;

const GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT: usize = 16;
const GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT: usize = 8;
const GBA_PPU_RGB555_COMPONENT_MASK: u16 = 0x001F;
const GBA_PPU_RGB555_GREEN_SHIFT: u16 = 5;
const GBA_PPU_RGB555_BLUE_SHIFT: u16 = 10;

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
        Self::new(brighten_rgb555_color(self.raw_value, u16::from(brightness_coefficient.effective_coefficient())))
    }

    pub fn darken(
        self,
        brightness_coefficient: GbaBrightnessCoefficient,
    ) -> Self {
        Self::new(darken_rgb555_color(self.raw_value, u16::from(brightness_coefficient.effective_coefficient())))
    }

    pub(crate) fn brighten_row(
        colors: [Self; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT],
        brightness_coefficient: GbaBrightnessCoefficient,
    ) -> [Self; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT] {
        brighten_rgb555_row(colors.map(Self::raw_value), u16::from(brightness_coefficient.effective_coefficient())).map(Self::new)
    }

    pub(crate) fn darken_row(
        colors: [Self; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT],
        brightness_coefficient: GbaBrightnessCoefficient,
    ) -> [Self; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT] {
        darken_rgb555_row(colors.map(Self::raw_value), u16::from(brightness_coefficient.effective_coefficient())).map(Self::new)
    }

    pub(crate) fn brighten_raw_color_slice(
        raw_colors: &mut [u16],
        brightness_coefficient: GbaBrightnessCoefficient,
    ) {
        transform_rgb555_color_slice_in_place(
            raw_colors,
            u16::from(brightness_coefficient.effective_coefficient()),
            GbaPpuColorTransform::Brighten,
        );
    }

    pub(crate) fn darken_raw_color_slice(
        raw_colors: &mut [u16],
        brightness_coefficient: GbaBrightnessCoefficient,
    ) {
        transform_rgb555_color_slice_in_place(
            raw_colors,
            u16::from(brightness_coefficient.effective_coefficient()),
            GbaPpuColorTransform::Darken,
        );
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaPpuColorTransform {
    Brighten,
    Darken,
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

fn brighten_rgb555_color(
    raw_color: u16,
    coefficient: u16,
) -> u16 {
    pack_rgb555_components(
        brighten_rgb555_component(raw_color & GBA_PPU_RGB555_COMPONENT_MASK, coefficient),
        brighten_rgb555_component((raw_color >> GBA_PPU_RGB555_GREEN_SHIFT) & GBA_PPU_RGB555_COMPONENT_MASK, coefficient),
        brighten_rgb555_component((raw_color >> GBA_PPU_RGB555_BLUE_SHIFT) & GBA_PPU_RGB555_COMPONENT_MASK, coefficient),
    )
}

fn darken_rgb555_color(
    raw_color: u16,
    coefficient: u16,
) -> u16 {
    pack_rgb555_components(
        darken_rgb555_component(raw_color & GBA_PPU_RGB555_COMPONENT_MASK, coefficient),
        darken_rgb555_component((raw_color >> GBA_PPU_RGB555_GREEN_SHIFT) & GBA_PPU_RGB555_COMPONENT_MASK, coefficient),
        darken_rgb555_component((raw_color >> GBA_PPU_RGB555_BLUE_SHIFT) & GBA_PPU_RGB555_COMPONENT_MASK, coefficient),
    )
}

fn brighten_rgb555_row(
    raw_colors: [u16; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT],
    coefficient: u16,
) -> [u16; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT] {
    brighten_rgb555_color_row_simd(Simd::<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>::from_array(raw_colors), coefficient).to_array()
}

fn darken_rgb555_row(
    raw_colors: [u16; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT],
    coefficient: u16,
) -> [u16; GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT] {
    darken_rgb555_color_row_simd(Simd::<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>::from_array(raw_colors), coefficient).to_array()
}

fn transform_rgb555_color_slice_in_place(
    raw_colors: &mut [u16],
    coefficient: u16,
    transform: GbaPpuColorTransform,
) {
    let (raw_color_chunks, raw_color_tail) = raw_colors.as_chunks_mut::<GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>();

    for raw_color_chunk in raw_color_chunks {
        *raw_color_chunk = match transform {
            GbaPpuColorTransform::Brighten => brighten_rgb555_color_chunk(*raw_color_chunk, coefficient),
            GbaPpuColorTransform::Darken => darken_rgb555_color_chunk(*raw_color_chunk, coefficient),
        };
    }

    for raw_color in raw_color_tail {
        *raw_color = match transform {
            GbaPpuColorTransform::Brighten => brighten_rgb555_color(*raw_color, coefficient),
            GbaPpuColorTransform::Darken => darken_rgb555_color(*raw_color, coefficient),
        };
    }
}

fn brighten_rgb555_color_chunk(
    raw_colors: [u16; GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT],
    coefficient: u16,
) -> [u16; GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT] {
    brighten_rgb555_color_chunk_simd(Simd::<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>::from_array(raw_colors), coefficient).to_array()
}

fn darken_rgb555_color_chunk(
    raw_colors: [u16; GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT],
    coefficient: u16,
) -> [u16; GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT] {
    darken_rgb555_color_chunk_simd(Simd::<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>::from_array(raw_colors), coefficient).to_array()
}

fn brighten_rgb555_color_row_simd(
    raw_colors: Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>,
    coefficient: u16,
) -> Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT> {
    let coefficient = Simd::splat(coefficient);
    let red = brighten_rgb555_component_row_simd(raw_colors & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK), coefficient);
    let green = brighten_rgb555_component_row_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );
    let blue = brighten_rgb555_component_row_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );

    red | (green << Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) | (blue << Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT))
}

fn darken_rgb555_color_row_simd(
    raw_colors: Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>,
    coefficient: u16,
) -> Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT> {
    let coefficient = Simd::splat(coefficient);
    let red = darken_rgb555_component_row_simd(raw_colors & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK), coefficient);
    let green = darken_rgb555_component_row_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );
    let blue = darken_rgb555_component_row_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );

    red | (green << Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) | (blue << Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT))
}

fn brighten_rgb555_color_chunk_simd(
    raw_colors: Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>,
    coefficient: u16,
) -> Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT> {
    let coefficient = Simd::splat(coefficient);
    let red = brighten_rgb555_component_chunk_simd(raw_colors & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK), coefficient);
    let green = brighten_rgb555_component_chunk_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );
    let blue = brighten_rgb555_component_chunk_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );

    red | (green << Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) | (blue << Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT))
}

fn darken_rgb555_color_chunk_simd(
    raw_colors: Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>,
    coefficient: u16,
) -> Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT> {
    let coefficient = Simd::splat(coefficient);
    let red = darken_rgb555_component_chunk_simd(raw_colors & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK), coefficient);
    let green = darken_rgb555_component_chunk_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );
    let blue = darken_rgb555_component_chunk_simd(
        (raw_colors >> Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT)) & Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK),
        coefficient,
    );

    red | (green << Simd::splat(GBA_PPU_RGB555_GREEN_SHIFT)) | (blue << Simd::splat(GBA_PPU_RGB555_BLUE_SHIFT))
}

fn brighten_rgb555_component(
    component: u16,
    coefficient: u16,
) -> u16 {
    component + (((GBA_PPU_RGB555_COMPONENT_MASK - component) * coefficient) >> 4)
}

fn darken_rgb555_component(
    component: u16,
    coefficient: u16,
) -> u16 {
    component - ((component * coefficient) >> 4)
}

fn brighten_rgb555_component_row_simd(
    component: Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>,
    coefficient: Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>,
) -> Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT> {
    component + (((Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK) - component) * coefficient) >> 4)
}

fn darken_rgb555_component_row_simd(
    component: Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>,
    coefficient: Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT>,
) -> Simd<u16, GBA_PPU_ROW_COLOR_SIMD_LANE_COUNT> {
    component - ((component * coefficient) >> 4)
}

fn brighten_rgb555_component_chunk_simd(
    component: Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>,
    coefficient: Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>,
) -> Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT> {
    component + (((Simd::splat(GBA_PPU_RGB555_COMPONENT_MASK) - component) * coefficient) >> 4)
}

fn darken_rgb555_component_chunk_simd(
    component: Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>,
    coefficient: Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT>,
) -> Simd<u16, GBA_PPU_COLOR_TRANSFORM_SIMD_LANE_COUNT> {
    component - ((component * coefficient) >> 4)
}

fn pack_rgb555_components(
    red: u16,
    green: u16,
    blue: u16,
) -> u16 {
    (red & GBA_PPU_RGB555_COMPONENT_MASK)
        | ((green & GBA_PPU_RGB555_COMPONENT_MASK) << GBA_PPU_RGB555_GREEN_SHIFT)
        | ((blue & GBA_PPU_RGB555_COMPONENT_MASK) << GBA_PPU_RGB555_BLUE_SHIFT)
}
