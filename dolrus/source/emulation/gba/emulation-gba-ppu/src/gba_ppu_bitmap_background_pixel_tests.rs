use emulation_gba_io::{GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaBackgroundId};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController};

const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn resolves_mode_3_bitmap_pixels_from_current_affine_coordinates_and_variant_color() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0403)?;
            ppu_controller.write_blend_control(register_bank, 0x00A4)?;
            ppu_controller.write_brightness_coefficient(register_bank, 0x0008)?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pc,
                0x0200,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::X,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                0x0100,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::Y,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                0x0200,
            )?;
            Ok(())
        })
        .unwrap();
    memory_map
        .write_video_ram_halfword(((8u32 * 240) + 4) * 2, 0x4210)
        .unwrap();

    let bitmap_pixel = ppu_controller
        .resolve_bitmap_background_pixel(&memory_map, 3)
        .unwrap()
        .unwrap();

    assert_eq!(bitmap_pixel.source_x(), 4);
    assert_eq!(bitmap_pixel.source_y(), 8);
    assert_eq!(bitmap_pixel.color(), GbaPpuColor::new(0x5EF7));
    assert!(bitmap_pixel.uses_variant_color());
}

#[test]
fn mode_4_uses_the_selected_frame_and_treats_palette_entry_zero_as_transparent() {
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
    memory_map.write_palette_entry(7, 0x1234).unwrap();
    memory_map
        .write_video_ram_halfword((5u32 * 240) + 10, 0x0003)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0000_A000 + (5u32 * 240) + 10, 0x0007)
        .unwrap();

    let visible_pixel = ppu_controller
        .resolve_bitmap_background_pixel(&memory_map, 0)
        .unwrap()
        .unwrap();

    assert_eq!(visible_pixel.source_x(), 10);
    assert_eq!(visible_pixel.source_y(), 5);
    assert_eq!(visible_pixel.color(), GbaPpuColor::new(0x1234));
    assert!(!visible_pixel.uses_variant_color());
    assert_eq!(
        ppu_controller
            .resolve_bitmap_background_pixel(&memory_map, 1)
            .unwrap(),
        None
    );
}

#[test]
fn mode_5_uses_scanline_affine_state_mosaic_anchors_and_mode_bounds() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0415)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0040)?;
            ppu_controller.write_mosaic_control(register_bank, 0x0013)?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pb,
                0x0300,
            )?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pc,
                0x0200,
            )?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pd,
                0x0400,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::X,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                0x0100,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::Y,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                0x0200,
            )?;
            ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
            Ok(())
        })
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0000_A000 + (((18u32 * 160) + 11) * 2), 0x56B5)
        .unwrap();

    let visible_pixel = ppu_controller
        .resolve_bitmap_background_pixel(&memory_map, 5)
        .unwrap()
        .unwrap();

    assert_eq!(visible_pixel.source_x(), 11);
    assert_eq!(visible_pixel.source_y(), 18);
    assert_eq!(visible_pixel.color(), GbaPpuColor::new(0x56B5));
    assert_eq!(
        ppu_controller
            .resolve_bitmap_background_pixel(&memory_map, 156)
            .unwrap(),
        None
    );
}
