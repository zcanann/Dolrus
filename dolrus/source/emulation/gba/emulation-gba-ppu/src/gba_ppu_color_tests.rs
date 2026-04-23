use emulation_gba_io::{GbaBlendAlphaCoefficients, GbaBrightnessCoefficient};

use crate::GbaPpuColor;

#[test]
fn applies_gba_rgb555_brightness_and_alpha_color_math() {
    let base_color = GbaPpuColor::new(0x4210);
    let top_color = GbaPpuColor::new(0x001F);

    assert_eq!(base_color.raw_value(), 0x4210);
    assert_eq!(base_color.red(), 16);
    assert_eq!(base_color.green(), 16);
    assert_eq!(base_color.blue(), 16);

    assert_eq!(
        base_color
            .brighten(GbaBrightnessCoefficient::new(0x0008))
            .raw_value(),
        0x5EF7
    );
    assert_eq!(
        base_color
            .darken(GbaBrightnessCoefficient::new(0x0008))
            .raw_value(),
        0x2108
    );
    assert_eq!(
        base_color
            .alpha_blend(top_color, GbaBlendAlphaCoefficients::new(0x0808))
            .raw_value(),
        0x2117
    );
}

#[test]
fn masks_unused_high_bits_from_raw_color_values() {
    let color = GbaPpuColor::new(0xFFFF);

    assert_eq!(color.raw_value(), 0x7FFF);
    assert_eq!(color.red(), 31);
    assert_eq!(color.green(), 31);
    assert_eq!(color.blue(), 31);
}

#[test]
fn simd_row_brightness_matches_scalar_color_math() {
    let colors = [
        GbaPpuColor::new(0x0000),
        GbaPpuColor::new(0x001F),
        GbaPpuColor::new(0x03E0),
        GbaPpuColor::new(0x7C00),
        GbaPpuColor::new(0x4210),
        GbaPpuColor::new(0x56B5),
        GbaPpuColor::new(0x1234),
        GbaPpuColor::new(0x7FFF),
    ];
    let brightness_coefficient = GbaBrightnessCoefficient::new(0x0008);

    assert_eq!(
        GbaPpuColor::brighten_row(colors, brightness_coefficient),
        colors.map(|color| color.brighten(brightness_coefficient))
    );
    assert_eq!(
        GbaPpuColor::darken_row(colors, brightness_coefficient),
        colors.map(|color| color.darken(brightness_coefficient))
    );
}

#[test]
fn simd_raw_color_slice_brightness_matches_scalar_color_math() {
    let brightness_coefficient = GbaBrightnessCoefficient::new(0x0008);
    let mut simd_brightened = [0u16; 19];
    let mut scalar_brightened = [0u16; 19];
    let mut simd_darkened = [0u16; 19];
    let mut scalar_darkened = [0u16; 19];

    for color_index in 0..simd_brightened.len() {
        let raw_color = (((color_index as u16).wrapping_mul(1973)) ^ ((color_index as u16) << 7) ^ 0x5A5A) & 0x7FFF;
        simd_brightened[color_index] = raw_color;
        scalar_brightened[color_index] = GbaPpuColor::new(raw_color)
            .brighten(brightness_coefficient)
            .raw_value();
        simd_darkened[color_index] = raw_color;
        scalar_darkened[color_index] = GbaPpuColor::new(raw_color)
            .darken(brightness_coefficient)
            .raw_value();
    }

    GbaPpuColor::brighten_raw_color_slice(&mut simd_brightened, brightness_coefficient);
    GbaPpuColor::darken_raw_color_slice(&mut simd_darkened, brightness_coefficient);

    assert_eq!(simd_brightened, scalar_brightened);
    assert_eq!(simd_darkened, scalar_darkened);
}
