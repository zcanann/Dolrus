use emulation_gba_io::{GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaBackgroundId};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController};

const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn resolves_mode_2_bg3_affine_pixels_with_wraparound_and_variant_color() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0882)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background3, 0x2108)?;
            ppu_controller.write_blend_control(register_bank, 0x0088)?;
            ppu_controller.write_brightness_coefficient(register_bank, 0x0008)?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background3,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background3,
                GbaAffineBackgroundParameterComponent::Pd,
                0x0100,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background3,
                GbaAffineBackgroundReferenceAxis::X,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                0xFF00,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background3,
                GbaAffineBackgroundReferenceAxis::X,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::High,
                0x0FFF,
            )?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(5, 0x4210).unwrap();
    memory_map.write_video_ram_halfword(0x080E, 0x0700).unwrap();
    memory_map.write_video_ram_halfword(0x81C6, 0x0500).unwrap();

    let affine_pixel = ppu_controller
        .resolve_affine_background_pixel(&memory_map, GbaAffineBackgroundId::Background3, 0)
        .unwrap()
        .unwrap();

    assert_eq!(affine_pixel.source_x(), 127);
    assert_eq!(affine_pixel.source_y(), 0);
    assert_eq!(affine_pixel.color(), GbaPpuColor::new(0x5EF7));
    assert!(affine_pixel.uses_variant_color());
}

#[test]
fn mode_1_affine_background_pixels_use_tile_palette_entries_and_treat_zero_as_transparent() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0401)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0200)?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pd,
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
    memory_map.write_video_ram_halfword(0x1000, 0x0300).unwrap();
    memory_map.write_video_ram_halfword(0x00EA, 0x0007).unwrap();

    let visible_pixel = ppu_controller
        .resolve_affine_background_pixel(&memory_map, GbaAffineBackgroundId::Background2, 0)
        .unwrap()
        .unwrap();

    assert_eq!(visible_pixel.source_x(), 10);
    assert_eq!(visible_pixel.source_y(), 5);
    assert_eq!(visible_pixel.color(), GbaPpuColor::new(0x1234));
    assert!(!visible_pixel.uses_variant_color());
    assert_eq!(
        ppu_controller
            .resolve_affine_background_pixel(&memory_map, GbaAffineBackgroundId::Background2, 1)
            .unwrap(),
        None
    );
}

#[test]
fn affine_background_pixels_use_mosaic_anchors_current_scanline_state_and_non_wrapping_bounds() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0402)?;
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
    memory_map.write_palette_entry(6, 0x56B5).unwrap();
    memory_map.write_video_ram_halfword(0x0020, 0x0900).unwrap();
    memory_map.write_video_ram_halfword(0x0252, 0x0600).unwrap();

    let visible_pixel = ppu_controller
        .resolve_affine_background_pixel(&memory_map, GbaAffineBackgroundId::Background2, 5)
        .unwrap()
        .unwrap();

    assert_eq!(visible_pixel.source_x(), 11);
    assert_eq!(visible_pixel.source_y(), 18);
    assert_eq!(visible_pixel.color(), GbaPpuColor::new(0x56B5));
    assert_eq!(
        ppu_controller
            .resolve_affine_background_pixel(&memory_map, GbaAffineBackgroundId::Background2, 156)
            .unwrap(),
        None
    );
}
