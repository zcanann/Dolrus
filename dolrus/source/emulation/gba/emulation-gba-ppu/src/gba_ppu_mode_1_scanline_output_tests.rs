use emulation_gba_io::{
    GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaBackgroundId, GbaBlendAlphaCoefficients,
};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController, GbaPpuObjectMode};

#[test]
fn resolves_mode_1_scanline_pixels_by_priority_across_text_affine_layers_then_backdrop() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0701)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background1, 0x0501)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0606)?;
            write_identity_affine_background(register_bank, &mut ppu_controller, GbaAffineBackgroundId::Background2)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_palette_entry(2, 0x03E0).unwrap();
    memory_map.write_palette_entry(3, 0x7C00).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x2800, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0020, 0x0020).unwrap();
    memory_map.write_video_ram_halfword(0x3000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x4042, 0x0003).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_1_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let background_0_pixel = scanline_output.pixel(0).unwrap();
    let background_1_pixel = scanline_output.pixel(1).unwrap();
    let affine_pixel = scanline_output.pixel(2).unwrap();
    let backdrop_pixel = scanline_output.pixel(3).unwrap();

    assert_eq!(scanline_output.scanline(), 0);
    assert_eq!(background_0_pixel.color(), GbaPpuColor::new(0x001F));
    assert_eq!(
        background_0_pixel
            .frontmost_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background0
    );
    assert!(
        background_0_pixel
            .frontmost_background()
            .unwrap()
            .text_background_pixel()
            .is_some()
    );
    assert!(!background_0_pixel.alpha_blended_with_backdrop());
    assert!(!background_0_pixel.uses_backdrop_only());

    assert_eq!(background_1_pixel.color(), GbaPpuColor::new(0x03E0));
    assert_eq!(
        background_1_pixel
            .frontmost_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background1
    );
    assert!(
        background_1_pixel
            .frontmost_background()
            .unwrap()
            .text_background_pixel()
            .is_some()
    );

    assert_eq!(affine_pixel.color(), GbaPpuColor::new(0x7C00));
    assert_eq!(affine_pixel.frontmost_background().unwrap().background_id(), GbaBackgroundId::Background2);
    assert_eq!(
        affine_pixel
            .frontmost_background()
            .unwrap()
            .affine_background_id(),
        Some(GbaAffineBackgroundId::Background2)
    );
    assert!(
        affine_pixel
            .frontmost_background()
            .unwrap()
            .affine_background_pixel()
            .is_some()
    );

    assert_eq!(backdrop_pixel.color(), GbaPpuColor::new(0x4210));
    assert_eq!(backdrop_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert!(backdrop_pixel.uses_backdrop_only());
}

#[test]
fn alpha_blends_frontmost_mode_1_text_pixels_with_lower_visible_affine_targets() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0501)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0605)?;
            ppu_controller.write_blend_control(register_bank, 0x0441)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            write_identity_affine_background(register_bank, &mut ppu_controller, GbaAffineBackgroundId::Background2)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_palette_entry(2, 0x03E0).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x3000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x4040, 0x0002).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_1_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background().unwrap().background_id(), GbaBackgroundId::Background0);
    assert_eq!(
        blended_pixel
            .alpha_target_2_background()
            .unwrap()
            .affine_background_id(),
        Some(GbaAffineBackgroundId::Background2)
    );
    assert!(!blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x03E0).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn alpha_blends_frontmost_mode_1_affine_pixels_with_backdrop_when_lower_text_targets_are_transparent() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0501)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0401)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0604)?;
            ppu_controller.write_blend_control(register_bank, 0x2144)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            write_identity_affine_background(register_bank, &mut ppu_controller, GbaAffineBackgroundId::Background2)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x03E0).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x3000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x4040, 0x0001).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_1_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background().unwrap().background_id(), GbaBackgroundId::Background2);
    assert_eq!(blended_pixel.alpha_target_2_background(), None);
    assert!(blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x4210).alpha_blend(GbaPpuColor::new(0x03E0), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn mode_1_object_pixels_take_priority_over_equal_priority_affine_backgrounds() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1401)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0604)?;
            write_identity_affine_background(register_bank, &mut ppu_controller, GbaAffineBackgroundId::Background2)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(1, 0x03E0).unwrap();
    memory_map.write_palette_entry(257, 0x7C00).unwrap();
    memory_map.write_video_ram_halfword(0x3000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x4040, 0x0001).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0000);

    let scanline_output = ppu_controller
        .resolve_mode_1_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let object_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(object_pixel.color(), GbaPpuColor::new(0x7C00));
    assert_eq!(object_pixel.frontmost_background(), None);
    assert_eq!(object_pixel.frontmost_object().unwrap().object_index(), 0);
    assert_eq!(object_pixel.frontmost_object().unwrap().mode(), GbaPpuObjectMode::Normal);
    assert!(!object_pixel.alpha_blended_with_backdrop());
    assert!(!object_pixel.uses_backdrop_only());
}

#[test]
fn alpha_blends_frontmost_mode_1_object_pixels_with_lower_visible_affine_targets() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1401)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0605)?;
            ppu_controller.write_blend_control(register_bank, 0x0450)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            write_identity_affine_background(register_bank, &mut ppu_controller, GbaAffineBackgroundId::Background2)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(1, 0x03E0).unwrap();
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x3000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x4040, 0x0001).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0000);

    let scanline_output = ppu_controller
        .resolve_mode_1_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background(), None);
    assert_eq!(blended_pixel.frontmost_object().unwrap().object_index(), 0);
    assert_eq!(
        blended_pixel
            .alpha_target_2_background()
            .unwrap()
            .affine_background_id(),
        Some(GbaAffineBackgroundId::Background2)
    );
    assert!(!blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x03E0).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn semi_transparent_mode_1_object_pixels_alpha_blend_with_backdrop_when_lower_affine_targets_are_transparent() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1401)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0604)?;
            ppu_controller.write_blend_control(register_bank, 0x2040)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            write_identity_affine_background(register_bank, &mut ppu_controller, GbaAffineBackgroundId::Background2)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x3000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x4040, 0x0000).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0400, 0x0000, 0x0000);

    let scanline_output = ppu_controller
        .resolve_mode_1_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background(), None);
    assert_eq!(blended_pixel.frontmost_object().unwrap().object_index(), 0);
    assert_eq!(blended_pixel.frontmost_object().unwrap().mode(), GbaPpuObjectMode::SemiTransparent);
    assert_eq!(blended_pixel.alpha_target_2_background(), None);
    assert!(blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x4210).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

fn write_object_attributes(
    memory_map: &mut GbaMemoryMap,
    object_index: u8,
    attribute_0: u16,
    attribute_1: u16,
    attribute_2: u16,
) {
    let object_byte_offset = u32::from(object_index) * 8;

    memory_map
        .write_object_attribute_halfword(object_byte_offset, attribute_0)
        .unwrap();
    memory_map
        .write_object_attribute_halfword(object_byte_offset + 2, attribute_1)
        .unwrap();
    memory_map
        .write_object_attribute_halfword(object_byte_offset + 4, attribute_2)
        .unwrap();
}

fn write_identity_affine_background(
    register_bank: &mut emulation_gba_io::GbaIoRegisterBank,
    ppu_controller: &mut GbaPpuController,
    background_id: GbaAffineBackgroundId,
) -> Result<(), common_errors::DolrusError> {
    ppu_controller.write_affine_background_parameter(register_bank, background_id, GbaAffineBackgroundParameterComponent::Pa, 0x0100)?;
    ppu_controller.write_affine_background_parameter(register_bank, background_id, GbaAffineBackgroundParameterComponent::Pd, 0x0100)?;
    ppu_controller.write_affine_background_reference_halfword(
        register_bank,
        background_id,
        GbaAffineBackgroundReferenceAxis::X,
        emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
        0,
    )?;
    ppu_controller.write_affine_background_reference_halfword(
        register_bank,
        background_id,
        GbaAffineBackgroundReferenceAxis::Y,
        emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
        0,
    )?;

    Ok(())
}
