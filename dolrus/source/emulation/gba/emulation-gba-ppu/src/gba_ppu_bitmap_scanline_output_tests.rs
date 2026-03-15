use emulation_gba_io::{
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaBlendAlphaCoefficients, GbaWindowAxis, GbaWindowId,
};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController};

#[test]
fn resolves_mode_4_scanline_pixels_to_bitmap_or_backdrop_based_on_palette_zero_transparency() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0414)?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::X,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                10u16 << 8,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::Y,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                5u16 << 8,
            )?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(7, 0x1234).unwrap();
    memory_map
        .write_video_ram_halfword(0x0000_A000 + (5u32 * 240) + 10, 0x0007)
        .unwrap();

    let scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let visible_pixel = scanline_output.pixel(0).unwrap();
    let transparent_pixel = scanline_output.pixel(1).unwrap();

    assert_eq!(scanline_output.scanline(), 0);
    assert_eq!(visible_pixel.color(), GbaPpuColor::new(0x1234));
    assert_eq!(visible_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert!(!visible_pixel.alpha_blended_with_backdrop());
    assert!(!visible_pixel.uses_backdrop_only());
    assert_eq!(visible_pixel.bitmap_background_pixel().unwrap().source_x(), 10);
    assert_eq!(visible_pixel.bitmap_background_pixel().unwrap().source_y(), 5);

    assert_eq!(transparent_pixel.color(), GbaPpuColor::new(0x4210));
    assert_eq!(transparent_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert!(!transparent_pixel.alpha_blended_with_backdrop());
    assert!(transparent_pixel.uses_backdrop_only());
}

#[test]
fn alpha_blends_mode_3_bitmap_pixels_with_backdrop_when_bg2_targets_backdrop() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0403)?;
            ppu_controller.write_blend_control(register_bank, 0x2044)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::X,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                0,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::Y,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                0,
            )?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_video_ram_halfword(0, 0x001F).unwrap();

    let scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert_eq!(blended_pixel.bitmap_background_pixel().unwrap().color(), GbaPpuColor::new(0x001F));
    assert!(blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x4210).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn uses_variant_backdrop_colors_for_out_of_bounds_mode_5_pixels_in_effect_enabled_window_segments() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x2405)?;
            ppu_controller.write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, 0xAABE)?;
            ppu_controller.write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, 0x0A1E)?;
            ppu_controller.write_window_control_register(register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x0020)?;
            ppu_controller.write_window_control_register(register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)?;
            ppu_controller.write_blend_control(register_bank, 0x00A0)?;
            ppu_controller.write_brightness_coefficient(register_bank, 0x0008)?;
            register_bank.set_vertical_count_value(20);
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();

    let scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let window_pixel = scanline_output.pixel(175).unwrap();
    let outside_window_pixel = scanline_output.pixel(195).unwrap();

    assert_eq!(scanline_output.scanline(), 20);
    assert_eq!(window_pixel.color(), GbaPpuColor::new(0x5EF7));
    assert_eq!(window_pixel.backdrop_color(), GbaPpuColor::new(0x5EF7));
    assert!(window_pixel.uses_backdrop_only());
    assert_eq!(outside_window_pixel.color(), GbaPpuColor::new(0x4210));
    assert_eq!(outside_window_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert!(outside_window_pixel.uses_backdrop_only());
}
