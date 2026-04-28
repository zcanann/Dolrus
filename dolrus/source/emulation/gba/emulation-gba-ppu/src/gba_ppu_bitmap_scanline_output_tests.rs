use common_types::ScratchVec;
use emulation_gba_io::{
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaBackgroundId, GbaBlendAlphaCoefficients, GbaWindowAxis, GbaWindowId,
};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuBitmapColorRun, GbaPpuBitmapDirectScanlineMissReason, GbaPpuBitmapDirectScanlinePath, GbaPpuColor, GbaPpuController, GbaPpuObjectMode};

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
    assert_eq!(visible_pixel.frontmost_object(), None);
    assert_eq!(visible_pixel.alpha_target_2_bitmap_background(), None);
    assert!(!visible_pixel.alpha_blended_with_backdrop());
    assert!(!visible_pixel.uses_backdrop_only());
    assert_eq!(visible_pixel.bitmap_background_pixel().unwrap().source_x(), 10);
    assert_eq!(visible_pixel.bitmap_background_pixel().unwrap().source_y(), 5);

    assert_eq!(transparent_pixel.color(), GbaPpuColor::new(0x4210));
    assert_eq!(transparent_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert_eq!(transparent_pixel.frontmost_object(), None);
    assert_eq!(transparent_pixel.alpha_target_2_bitmap_background(), None);
    assert!(!transparent_pixel.alpha_blended_with_backdrop());
    assert!(transparent_pixel.uses_backdrop_only());
}

#[test]
fn direct_bitmap_run_writer_matches_the_resolved_mode_4_scanline_output() {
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

    let resolved_scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut bitmap_color_runs = ScratchVec::new();
    memory_map
        .with_io_register_bank(|register_bank| {
            ppu_controller.write_bitmap_scanline_colors_and_runs_from_register_bank(register_bank, &memory_map, 0, &mut written_colors, &mut bitmap_color_runs)
        })
        .unwrap();

    assert_eq!(written_colors.as_slice(), resolved_scanline_output.colors());
    assert_eq!(
        bitmap_color_runs.as_slice(),
        &[
            GbaPpuBitmapColorRun::new(0, 1, GbaPpuColor::new(0x1234)),
            GbaPpuBitmapColorRun::new(1, 240, GbaPpuColor::new(0x4210)),
        ]
    );
}

#[test]
fn direct_bitmap_run_writer_copies_simple_mode_3_rows_without_full_compositing() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0403)?;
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
    memory_map.write_video_ram_halfword(0, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(2, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(4, 0x03E0).unwrap();

    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut bitmap_color_runs = ScratchVec::new();
    memory_map
        .with_io_register_bank(|register_bank| {
            ppu_controller.write_bitmap_scanline_colors_and_runs_from_register_bank(register_bank, &memory_map, 0, &mut written_colors, &mut bitmap_color_runs)
        })
        .unwrap();

    assert_eq!(written_colors[0], GbaPpuColor::new(0x001F));
    assert_eq!(written_colors[1], GbaPpuColor::new(0x001F));
    assert_eq!(written_colors[2], GbaPpuColor::new(0x03E0));
    assert_eq!(
        bitmap_color_runs.as_slice(),
        &[
            GbaPpuBitmapColorRun::new(0, 2, GbaPpuColor::new(0x001F)),
            GbaPpuBitmapColorRun::new(2, 3, GbaPpuColor::new(0x03E0)),
            GbaPpuBitmapColorRun::new(3, 240, GbaPpuColor::new(0)),
        ]
    );
}

#[test]
fn direct_bitmap_run_writer_copies_simple_mode_5_rows_and_uses_backdrop_outside_the_bitmap() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0405)?;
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
    memory_map.write_video_ram_halfword(2, 0x03E0).unwrap();

    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut bitmap_color_runs = ScratchVec::new();
    memory_map
        .with_io_register_bank(|register_bank| {
            ppu_controller.write_bitmap_scanline_colors_and_runs_from_register_bank(register_bank, &memory_map, 0, &mut written_colors, &mut bitmap_color_runs)
        })
        .unwrap();

    assert_eq!(written_colors[0], GbaPpuColor::new(0x001F));
    assert_eq!(written_colors[1], GbaPpuColor::new(0x03E0));
    assert_eq!(written_colors[2], GbaPpuColor::new(0));
    assert_eq!(written_colors[159], GbaPpuColor::new(0));
    assert_eq!(written_colors[160], GbaPpuColor::new(0x4210));
    assert_eq!(
        bitmap_color_runs.as_slice(),
        &[
            GbaPpuBitmapColorRun::new(0, 1, GbaPpuColor::new(0x001F)),
            GbaPpuBitmapColorRun::new(1, 2, GbaPpuColor::new(0x03E0)),
            GbaPpuBitmapColorRun::new(2, 160, GbaPpuColor::new(0)),
            GbaPpuBitmapColorRun::new(160, 240, GbaPpuColor::new(0x4210)),
        ]
    );
}

#[test]
fn direct_bitmap_run_writer_overlays_frontmost_objects_when_color_effects_are_disabled() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1403)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0001)?;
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
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0, 0x03E0).unwrap();
    memory_map.write_video_ram_halfword(2, 0x03E0).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_4000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0200);

    let resolved_scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut bitmap_color_runs = ScratchVec::new();
    memory_map
        .with_io_register_bank(|register_bank| {
            ppu_controller.write_bitmap_scanline_colors_and_runs_from_register_bank(register_bank, &memory_map, 0, &mut written_colors, &mut bitmap_color_runs)
        })
        .unwrap();

    assert_eq!(written_colors.as_slice(), resolved_scanline_output.colors());
    assert_eq!(written_colors[0], GbaPpuColor::new(0x001F));
    assert_eq!(written_colors[1], GbaPpuColor::new(0x03E0));
    assert_eq!(
        bitmap_color_runs.as_slice(),
        &[
            GbaPpuBitmapColorRun::new(0, 1, GbaPpuColor::new(0x001F)),
            GbaPpuBitmapColorRun::new(1, 2, GbaPpuColor::new(0x03E0)),
            GbaPpuBitmapColorRun::new(2, 240, GbaPpuColor::new(0)),
        ]
    );
}

#[test]
fn generic_bitmap_run_writer_overlays_frontmost_objects_when_color_effects_are_disabled() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x3403)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0001)?;
            ppu_controller.write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, 0x00F0)?;
            ppu_controller.write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, 0x00A0)?;
            ppu_controller.write_window_control_register(register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x0014)?;
            ppu_controller.write_window_control_register(register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)?;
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
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0, 0x03E0).unwrap();
    memory_map.write_video_ram_halfword(2, 0x03E0).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_4000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0200);

    let direct_path = ppu_controller
        .classify_bitmap_direct_scanline_path(&memory_map)
        .unwrap();
    let resolved_scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut bitmap_color_runs = ScratchVec::new();
    memory_map
        .with_io_register_bank(|register_bank| {
            ppu_controller.write_bitmap_scanline_colors_and_runs_from_register_bank(register_bank, &memory_map, 0, &mut written_colors, &mut bitmap_color_runs)
        })
        .unwrap();

    assert_eq!(
        direct_path,
        GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::WindowEnabled)
    );
    assert_eq!(written_colors.as_slice(), resolved_scanline_output.colors());
    assert_eq!(written_colors[0], GbaPpuColor::new(0x001F));
    assert_eq!(written_colors[1], GbaPpuColor::new(0x03E0));
    assert_eq!(
        bitmap_color_runs.as_slice(),
        &[
            GbaPpuBitmapColorRun::new(0, 1, GbaPpuColor::new(0x001F)),
            GbaPpuBitmapColorRun::new(1, 2, GbaPpuColor::new(0x03E0)),
            GbaPpuBitmapColorRun::new(2, 240, GbaPpuColor::new(0)),
        ]
    );
}

#[test]
fn classifies_direct_bitmap_scanline_fast_path_with_source_origin() {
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
                3u16 << 8,
            )?;
            ppu_controller.write_affine_background_reference_halfword(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundReferenceAxis::Y,
                emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                4u16 << 8,
            )?;
            Ok(())
        })
        .unwrap();

    let direct_path = ppu_controller
        .classify_bitmap_direct_scanline_path(&memory_map)
        .unwrap();

    assert_eq!(direct_path, GbaPpuBitmapDirectScanlinePath::Mode4 { source_x: 3, source_y: 4 });
    assert!(direct_path.is_hit());
    assert_eq!(direct_path.miss_reason(), None);
}

#[test]
fn classifies_direct_bitmap_scanline_miss_reason_for_generic_fallback() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0414)?;
            ppu_controller.write_blend_control(register_bank, 0x0040)?;
            ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            Ok(())
        })
        .unwrap();

    let direct_path = ppu_controller
        .classify_bitmap_direct_scanline_path(&memory_map)
        .unwrap();

    assert_eq!(
        direct_path,
        GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::BlendingEnabled)
    );
    assert!(!direct_path.is_hit());
    assert_eq!(direct_path.miss_reason(), Some(GbaPpuBitmapDirectScanlineMissReason::BlendingEnabled));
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
    assert_eq!(blended_pixel.frontmost_object(), None);
    assert_eq!(blended_pixel.alpha_target_2_bitmap_background(), None);
    assert!(blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x4210).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn mode_3_object_pixels_take_priority_over_equal_priority_bitmap_backgrounds() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1403)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0000)?;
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
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0, 0x03E0).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_4000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0200);

    let scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let object_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(object_pixel.color(), GbaPpuColor::new(0x001F));
    assert_eq!(object_pixel.frontmost_bitmap_background(), None);
    assert_eq!(object_pixel.frontmost_object().unwrap().object_index(), 0);
    assert_eq!(object_pixel.frontmost_object().unwrap().mode(), GbaPpuObjectMode::Normal);
    assert_eq!(object_pixel.alpha_target_2_bitmap_background(), None);
    assert!(!object_pixel.alpha_blended_with_backdrop());
    assert!(!object_pixel.uses_backdrop_only());
}

#[test]
fn alpha_blends_frontmost_mode_3_object_pixels_with_lower_visible_bitmap_targets() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1403)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0001)?;
            ppu_controller.write_blend_control(register_bank, 0x0450)?;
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
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0, 0x03E0).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_4000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0200);

    let scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_bitmap_background(), None);
    assert_eq!(blended_pixel.frontmost_object().unwrap().object_index(), 0);
    assert_eq!(
        blended_pixel
            .alpha_target_2_bitmap_background()
            .unwrap()
            .color(),
        GbaPpuColor::new(0x03E0)
    );
    assert!(!blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x03E0).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn semi_transparent_mode_4_object_pixels_alpha_blend_with_backdrop_when_lower_bitmap_targets_are_transparent() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1404)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0001)?;
            ppu_controller.write_blend_control(register_bank, 0x2040)?;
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
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_4000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0400, 0x0000, 0x0200);

    let scanline_output = ppu_controller
        .resolve_bitmap_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_bitmap_background(), None);
    assert_eq!(blended_pixel.frontmost_object().unwrap().object_index(), 0);
    assert_eq!(blended_pixel.frontmost_object().unwrap().mode(), GbaPpuObjectMode::SemiTransparent);
    assert_eq!(blended_pixel.alpha_target_2_bitmap_background(), None);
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
