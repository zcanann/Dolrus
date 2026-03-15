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
