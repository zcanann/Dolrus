use emulation_gba_io::{GbaBackgroundId, GbaBlendAlphaCoefficients};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController, GbaPpuObjectMode};

#[test]
fn mode_0_render_context_packages_the_current_planner_stack_once_per_scanline() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0300)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background1, 0x0501)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();

    let register_bank = memory_map.io_register_bank().unwrap();
    let scanline_preparation = ppu_controller.prepare_scanline(register_bank).unwrap();
    let render_context = scanline_preparation
        .prepare_mode_0_render_context(&memory_map)
        .unwrap()
        .unwrap();

    assert_eq!(render_context.scanline_preparation(), scanline_preparation);
    assert_eq!(render_context.compositing_segments().len(), render_context.compositing_plan().segment_count());
    assert_eq!(render_context.backdrop_segments().len(), render_context.compositing_plan().segment_count());
    assert_eq!(render_context.layer_plan().visibility(), render_context.visibility());
}

#[test]
fn mode_0_render_context_exposes_the_current_final_color_inputs() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0300)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_blend_control(register_bank, 0x2241)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();

    let register_bank = memory_map.io_register_bank().unwrap();
    let scanline_preparation = ppu_controller.prepare_scanline(register_bank).unwrap();
    let render_context = scanline_preparation
        .prepare_mode_0_render_context(&memory_map)
        .unwrap()
        .unwrap();
    let background_layer = render_context
        .layer_plan()
        .segment_containing_pixel(0)
        .unwrap()
        .background_layer(GbaBackgroundId::Background0)
        .unwrap();
    let mut render_context_cache = crate::GbaPpuTextBackgroundPixelCache::new();
    let mut preparation_cache = crate::GbaPpuTextBackgroundPixelCache::new();

    assert_eq!(render_context.scanline(), scanline_preparation.scanline());
    assert_eq!(render_context.blend_control(), scanline_preparation.blend_control());
    assert_eq!(render_context.blend_alpha_coefficients(), scanline_preparation.blend_alpha_coefficients());
    assert_eq!(
        render_context
            .resolve_text_background_pixel_with_cache(&memory_map, background_layer, 0, &mut render_context_cache)
            .unwrap(),
        scanline_preparation
            .resolve_text_background_pixel_from_background_layer_with_cache(&memory_map, background_layer, 0, &mut preparation_cache)
            .unwrap()
    );
    assert_eq!(
        render_context
            .resolve_frontmost_object_pixel(&memory_map, 0)
            .unwrap(),
        scanline_preparation
            .resolve_object_pixel_from_visibility_with_cache(&memory_map, render_context.visibility(), render_context.object_cache(), 0,)
            .unwrap()
    );
}

#[test]
fn controller_owned_mode_0_workspace_clears_cached_text_background_rows_between_queries() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();

    let first_scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    assert_eq!(
        first_scanline_output
            .pixel(0)
            .unwrap()
            .frontmost_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background0
    );

    memory_map.write_video_ram_halfword(0x0000, 0x0000).unwrap();

    let second_scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let second_pixel = second_scanline_output.pixel(0).unwrap();

    assert!(second_pixel.uses_backdrop_only());
    assert_eq!(second_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert_eq!(second_pixel.color(), GbaPpuColor::new(0x4210));
}

#[test]
fn standalone_mode_0_preparation_paths_match_the_controller_owned_workspace_path() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0300)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();

    let register_bank = memory_map.io_register_bank().unwrap();
    let scanline_preparation = ppu_controller.prepare_scanline(register_bank).unwrap();
    let direct_mode_0_output = scanline_preparation
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let generic_scanline_output = scanline_preparation
        .resolve_scanline_output(&memory_map)
        .unwrap();
    let controller_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();

    assert_eq!(direct_mode_0_output, controller_output);
    assert_eq!(generic_scanline_output.color(0), controller_output.pixel(0).map(|pixel| pixel.color()));
    assert_eq!(generic_scanline_output.scanline(), controller_output.scanline());
}

#[test]
fn resolves_mode_0_scanline_pixels_by_priority_across_text_layers_then_backdrop() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0F00)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background1, 0x0501)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0602)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background3, 0x0703)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_palette_entry(2, 0x03E0).unwrap();
    memory_map.write_palette_entry(3, 0x7C00).unwrap();
    memory_map.write_palette_entry(4, 0x1234).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x2800, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x3000, 0x0002).unwrap();
    memory_map.write_video_ram_halfword(0x3800, 0x0003).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0020, 0x0020).unwrap();
    memory_map.write_video_ram_halfword(0x0040, 0x0300).unwrap();
    memory_map.write_video_ram_halfword(0x0060, 0x4000).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let background_0_pixel = scanline_output.pixel(0).unwrap();
    let background_1_pixel = scanline_output.pixel(1).unwrap();
    let background_2_pixel = scanline_output.pixel(2).unwrap();
    let background_3_pixel = scanline_output.pixel(3).unwrap();
    let backdrop_pixel = scanline_output.pixel(4).unwrap();

    assert_eq!(scanline_output.scanline(), 0);
    assert_eq!(background_0_pixel.color(), GbaPpuColor::new(0x001F));
    assert_eq!(
        background_0_pixel
            .frontmost_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background0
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

    assert_eq!(background_2_pixel.color(), GbaPpuColor::new(0x7C00));
    assert_eq!(
        background_2_pixel
            .frontmost_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background2
    );

    assert_eq!(background_3_pixel.color(), GbaPpuColor::new(0x1234));
    assert_eq!(
        background_3_pixel
            .frontmost_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background3
    );

    assert_eq!(backdrop_pixel.color(), GbaPpuColor::new(0x4210));
    assert_eq!(backdrop_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert!(backdrop_pixel.uses_backdrop_only());
}

#[test]
fn alpha_blends_frontmost_mode_0_text_pixels_with_lower_visible_text_targets() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0300)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background1, 0x0501)?;
            ppu_controller.write_blend_control(register_bank, 0x0241)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_palette_entry(2, 0x03E0).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x2800, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0020, 0x0002).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background().unwrap().background_id(), GbaBackgroundId::Background0);
    assert_eq!(
        blended_pixel
            .alpha_target_2_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background1
    );
    assert!(!blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x03E0).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn alpha_blends_frontmost_mode_0_text_pixels_with_backdrop_when_lower_text_targets_are_transparent() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0300)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background1, 0x0501)?;
            ppu_controller.write_blend_control(register_bank, 0x2241)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x2800, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0020, 0x0000).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background().unwrap().background_id(), GbaBackgroundId::Background0);
    assert_eq!(blended_pixel.alpha_target_2_background(), None);
    assert!(blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x4210).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn alpha_blends_single_visible_mode_0_text_background_with_backdrop() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_blend_control(register_bank, 0x2041)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background().unwrap().background_id(), GbaBackgroundId::Background0);
    assert_eq!(blended_pixel.alpha_target_2_background(), None);
    assert!(blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x4210).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn resolves_mode_0_scanline_pixels_from_backdrop_when_no_backgrounds_are_visible() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0000)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let backdrop_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(backdrop_pixel.color(), GbaPpuColor::new(0x4210));
    assert_eq!(backdrop_pixel.backdrop_color(), GbaPpuColor::new(0x4210));
    assert_eq!(backdrop_pixel.frontmost_background(), None);
    assert_eq!(backdrop_pixel.frontmost_object(), None);
    assert!(backdrop_pixel.uses_backdrop_only());
}

#[test]
fn mode_0_workspace_text_row_generation_preserves_flipped_tile_row_order_across_a_tile_span() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(palette_index, 0x0200 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x2000, 0x0400).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x4321).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x8765).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();

    for pixel in 0..8u16 {
        let resolved_pixel = scanline_output.pixel(pixel).unwrap();
        let expected_palette_index = 8 - usize::from(pixel);

        assert_eq!(
            resolved_pixel.color(),
            GbaPpuColor::new(0x0200 + expected_palette_index as u16),
            "pixel {pixel} resolved the wrong flipped tile-row color"
        );
        assert_eq!(resolved_pixel.frontmost_background().unwrap().background_id(), GbaBackgroundId::Background0);
    }
}

#[test]
fn mode_0_workspace_text_row_generation_wraps_non_mosaic_source_x_across_background_width() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0180)?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background0,
                emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal,
                252,
            )?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=15usize {
        memory_map
            .write_palette_entry(palette_index, 0x0500 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x0800, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x083E, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0A09).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x0C0B).unwrap();
    memory_map.write_video_ram_halfword(0x0004, 0x0E0D).unwrap();
    memory_map.write_video_ram_halfword(0x0006, 0x010F).unwrap();
    memory_map.write_video_ram_halfword(0x07C0, 0x0201).unwrap();
    memory_map.write_video_ram_halfword(0x07C2, 0x0403).unwrap();
    memory_map.write_video_ram_halfword(0x07C4, 0x0605).unwrap();
    memory_map.write_video_ram_halfword(0x07C6, 0x0807).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();

    for pixel in 0..8u16 {
        let resolved_pixel = scanline_output.pixel(pixel).unwrap();
        let expected_source_x = if pixel < 4 { 252 + pixel } else { pixel - 4 };
        let expected_palette_index = if pixel < 4 { 5 + usize::from(pixel) } else { 9 + usize::from(pixel - 4) };

        assert_eq!(
            resolved_pixel.color(),
            GbaPpuColor::new(0x0500 + expected_palette_index as u16),
            "pixel {pixel} resolved the wrong wrapped tile-row color"
        );
        assert_eq!(
            resolved_pixel
                .frontmost_background()
                .unwrap()
                .background_pixel()
                .source_x(),
            expected_source_x,
            "pixel {pixel} recorded the wrong wrapped source x"
        );
    }
}

#[test]
fn mode_0_workspace_text_row_generation_applies_variant_colors_across_a_tile_span() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0180)?;
            ppu_controller.write_blend_control(register_bank, 0x0081)?;
            ppu_controller.write_brightness_coefficient(register_bank, 0x0008)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(palette_index, 0x0600 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x0800, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0201).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x0403).unwrap();
    memory_map.write_video_ram_halfword(0x0004, 0x0605).unwrap();
    memory_map.write_video_ram_halfword(0x0006, 0x0807).unwrap();

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();

    for pixel in 0..8u16 {
        let resolved_pixel = scanline_output.pixel(pixel).unwrap();
        let expected_base_color = GbaPpuColor::new(0x0601 + pixel);

        assert_eq!(
            resolved_pixel.color(),
            expected_base_color.brighten(emulation_gba_io::GbaBrightnessCoefficient::new(0x0008)),
            "pixel {pixel} resolved the wrong variant tile-row color"
        );
        assert!(
            resolved_pixel
                .frontmost_background()
                .unwrap()
                .background_pixel()
                .uses_variant_color(),
            "pixel {pixel} did not preserve the variant-color marker"
        );
    }
}

#[test]
fn mode_0_object_pixels_take_priority_over_equal_priority_backgrounds() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_palette_entry(257, 0x7C00).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0000);

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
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
fn mode_0_workspace_object_row_generation_preserves_flipped_tile_row_order_across_a_tile_span() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1100)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(256 + palette_index, 0x0300 + palette_index as u16)
            .unwrap();
    }

    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x4321)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0002, 0x8765)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x1000, 0x0000);

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();

    for pixel in 0..8u16 {
        let resolved_pixel = scanline_output.pixel(pixel).unwrap();
        let expected_palette_index = 8 - usize::from(pixel);

        assert_eq!(
            resolved_pixel.color(),
            GbaPpuColor::new(0x0300 + expected_palette_index as u16),
            "pixel {pixel} resolved the wrong flipped object tile-row color"
        );
        assert_eq!(resolved_pixel.frontmost_background(), None);
        assert_eq!(resolved_pixel.frontmost_object().unwrap().object_index(), 0);
    }
}

#[test]
fn alpha_blends_frontmost_mode_0_object_pixels_with_lower_visible_text_targets() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0401)?;
            ppu_controller.write_blend_control(register_bank, 0x0150)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(1, 0x03E0).unwrap();
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0000);

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
        .unwrap()
        .unwrap();
    let blended_pixel = scanline_output.pixel(0).unwrap();

    assert_eq!(blended_pixel.frontmost_background(), None);
    assert_eq!(blended_pixel.frontmost_object().unwrap().object_index(), 0);
    assert_eq!(
        blended_pixel
            .alpha_target_2_background()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background0
    );
    assert!(!blended_pixel.alpha_blended_with_backdrop());
    assert_eq!(
        blended_pixel.color(),
        GbaPpuColor::new(0x03E0).alpha_blend(GbaPpuColor::new(0x001F), GbaBlendAlphaCoefficients::new(0x0808))
    );
}

#[test]
fn semi_transparent_mode_0_object_pixels_alpha_blend_with_backdrop_when_lower_text_targets_are_transparent() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0401)?;
            ppu_controller.write_blend_control(register_bank, 0x2040)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(0, 0x4210).unwrap();
    memory_map.write_palette_entry(257, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0000).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0001)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x0400, 0x0000, 0x0000);

    let scanline_output = ppu_controller
        .resolve_mode_0_scanline_output(&memory_map)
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
