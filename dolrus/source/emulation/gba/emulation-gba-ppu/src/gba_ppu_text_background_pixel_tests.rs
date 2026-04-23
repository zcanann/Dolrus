use emulation_gba_io::GbaBackgroundId;
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController, GbaPpuTextBackgroundPixelCache};

const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn resolves_mode_0_text_pixels_from_large_screenblocks_with_flips_and_palette_banks() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0xC204)?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background0,
                emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal,
                260,
            )?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background0,
                emulation_gba_io::GbaBackgroundOffsetAxis::Vertical,
                261,
            )?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(117, 0x4210).unwrap();
    memory_map.write_video_ram_halfword(0x2800, 0x7C03).unwrap();
    memory_map.write_video_ram_byte(0x4069, 0x50).unwrap();

    let text_pixel = ppu_controller
        .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background0, 0)
        .unwrap()
        .unwrap();

    assert_eq!(text_pixel.source_x(), 260);
    assert_eq!(text_pixel.source_y(), 261);
    assert_eq!(text_pixel.color(), GbaPpuColor::new(0x4210));
    assert!(!text_pixel.uses_variant_color());
}

#[test]
fn mode_1_text_pixels_use_256_color_tiles_and_variant_palette_but_ignore_affine_layers() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0601)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background1, 0x0488)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background2, 0x0000)?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background1,
                emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal,
                10,
            )?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background1,
                emulation_gba_io::GbaBackgroundOffsetAxis::Vertical,
                1,
            )?;
            ppu_controller.write_blend_control(register_bank, 0x0082)?;
            ppu_controller.write_brightness_coefficient(register_bank, 0x0008)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(9, 0x001F).unwrap();
    memory_map.write_video_ram_halfword(0x2002, 0x0004).unwrap();
    memory_map.write_video_ram_halfword(0x810C, 0x0009).unwrap();

    let text_pixel = ppu_controller
        .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background1, 2)
        .unwrap()
        .unwrap();

    assert_eq!(text_pixel.source_x(), 12);
    assert_eq!(text_pixel.source_y(), 1);
    assert_eq!(
        text_pixel.color(),
        GbaPpuColor::new(0x001F).brighten(emulation_gba_io::GbaBrightnessCoefficient::new(0x0008))
    );
    assert!(text_pixel.uses_variant_color());
    assert_eq!(
        ppu_controller
            .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background2, 2)
            .unwrap(),
        None
    );
}

#[test]
fn text_background_pixels_use_mosaic_anchors_and_current_scanline_state() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0800)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background3, 0x0040)?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background3,
                emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal,
                7,
            )?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background3,
                emulation_gba_io::GbaBackgroundOffsetAxis::Vertical,
                5,
            )?;
            ppu_controller.write_mosaic_control(register_bank, 0x0013)?;
            ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
            Ok(())
        })
        .unwrap();
    memory_map.write_palette_entry(6, 0x56B5).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x0002).unwrap();
    memory_map.write_video_ram_byte(0x005D, 0x60).unwrap();

    let anchor_pixel = ppu_controller
        .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background3, 5)
        .unwrap()
        .unwrap();
    let repeated_pixel = ppu_controller
        .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background3, 6)
        .unwrap()
        .unwrap();

    assert_eq!(anchor_pixel.source_x(), 11);
    assert_eq!(anchor_pixel.source_y(), 7);
    assert_eq!(anchor_pixel.color(), GbaPpuColor::new(0x56B5));
    assert_eq!(repeated_pixel.source_x(), 11);
    assert_eq!(repeated_pixel.source_y(), 7);
    assert_eq!(repeated_pixel.color(), GbaPpuColor::new(0x56B5));
}

#[test]
fn text_background_4bpp_tile_rows_preserve_adjacent_pixel_order_across_the_full_tile_width() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0100)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(palette_index, 0x0100 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x0800, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x4321).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x8765).unwrap();

    for pixel in 0..8u16 {
        let text_pixel = ppu_controller
            .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background0, pixel)
            .unwrap()
            .unwrap();

        assert_eq!(text_pixel.source_x(), pixel);
        assert_eq!(text_pixel.source_y(), 0);
        assert_eq!(
            text_pixel.color(),
            GbaPpuColor::new(0x0101 + pixel),
            "pixel {pixel} resolved the wrong palette entry"
        );
    }
}

#[test]
fn text_background_8bpp_tile_rows_preserve_adjacent_pixel_order_across_the_full_tile_width() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0180)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(palette_index, 0x0300 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x0800, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0201).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x0403).unwrap();
    memory_map.write_video_ram_halfword(0x0004, 0x0605).unwrap();
    memory_map.write_video_ram_halfword(0x0006, 0x0807).unwrap();

    for pixel in 0..8u16 {
        let text_pixel = ppu_controller
            .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background0, pixel)
            .unwrap()
            .unwrap();

        assert_eq!(text_pixel.source_x(), pixel);
        assert_eq!(text_pixel.source_y(), 0);
        assert_eq!(
            text_pixel.color(),
            GbaPpuColor::new(0x0301 + pixel),
            "pixel {pixel} resolved the wrong 8bpp palette entry"
        );
    }
}

#[test]
fn text_background_8bpp_flipped_tile_rows_preserve_adjacent_pixel_order_across_the_full_tile_width() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0480)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(palette_index, 0x0400 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x2000, 0x0400).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0201).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x0403).unwrap();
    memory_map.write_video_ram_halfword(0x0004, 0x0605).unwrap();
    memory_map.write_video_ram_halfword(0x0006, 0x0807).unwrap();

    for pixel in 0..8u16 {
        let text_pixel = ppu_controller
            .resolve_text_background_pixel(&memory_map, GbaBackgroundId::Background0, pixel)
            .unwrap()
            .unwrap();
        let expected_palette_index = 8 - usize::from(pixel);

        assert_eq!(text_pixel.source_x(), pixel);
        assert_eq!(text_pixel.source_y(), 0);
        assert_eq!(
            text_pixel.color(),
            GbaPpuColor::new(0x0400 + expected_palette_index as u16),
            "pixel {pixel} resolved the wrong flipped 8bpp palette entry"
        );
    }
}

#[test]
fn direct_text_background_layer_resolution_with_cache_matches_layer_plan_resolution_across_a_tile_span() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0100)?;
            ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0xC204)?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background0,
                emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal,
                260,
            )?;
            ppu_controller.write_background_offset(
                register_bank,
                GbaBackgroundId::Background0,
                emulation_gba_io::GbaBackgroundOffsetAxis::Vertical,
                261,
            )?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(112 + palette_index, 0x4200 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x2800, 0x7003).unwrap();
    memory_map.write_video_ram_halfword(0x4068, 0x4321).unwrap();
    memory_map.write_video_ram_halfword(0x406A, 0x8765).unwrap();

    memory_map
        .with_io_register_bank(|register_bank| {
            let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
            let layer_plan = scanline_preparation.resolve_layer_plan();
            let background_layer = layer_plan
                .segment_containing_pixel(0)
                .unwrap()
                .background_layer(GbaBackgroundId::Background0)
                .unwrap();
            let mut cache = GbaPpuTextBackgroundPixelCache::new();

            for pixel in 0..8u16 {
                let from_layer_plan =
                    scanline_preparation.resolve_text_background_pixel_from_layer_plan(&memory_map, layer_plan, GbaBackgroundId::Background0, pixel)?;
                let from_background_layer = scanline_preparation.resolve_text_background_pixel_from_background_layer(&memory_map, background_layer, pixel)?;
                let from_cached_background_layer =
                    scanline_preparation.resolve_text_background_pixel_from_background_layer_with_cache(&memory_map, background_layer, pixel, &mut cache)?;

                assert_eq!(
                    from_background_layer, from_layer_plan,
                    "pixel {pixel} direct background-layer resolution diverged"
                );
                assert_eq!(
                    from_cached_background_layer, from_layer_plan,
                    "pixel {pixel} cached background-layer resolution diverged"
                );
            }

            Ok(())
        })
        .unwrap();
}

#[test]
fn cached_variant_text_background_layer_resolution_matches_uncached_resolution_across_a_tile_span() {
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
            .write_palette_entry(palette_index, 0x1200 + palette_index as u16)
            .unwrap();
    }

    memory_map.write_video_ram_halfword(0x0800, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0201).unwrap();
    memory_map.write_video_ram_halfword(0x0002, 0x0403).unwrap();
    memory_map.write_video_ram_halfword(0x0004, 0x0605).unwrap();
    memory_map.write_video_ram_halfword(0x0006, 0x0807).unwrap();

    memory_map
        .with_io_register_bank(|register_bank| {
            let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
            let layer_plan = scanline_preparation.resolve_layer_plan();
            let background_layer = layer_plan
                .segment_containing_pixel(0)
                .unwrap()
                .background_layer(GbaBackgroundId::Background0)
                .unwrap();
            let mut cache = GbaPpuTextBackgroundPixelCache::new();

            for pixel in 0..8u16 {
                let uncached = scanline_preparation.resolve_text_background_pixel_from_background_layer(&memory_map, background_layer, pixel)?;
                let cached =
                    scanline_preparation.resolve_text_background_pixel_from_background_layer_with_cache(&memory_map, background_layer, pixel, &mut cache)?;

                assert_eq!(cached, uncached, "pixel {pixel} cached variant text background resolution diverged");
            }

            Ok(())
        })
        .unwrap();
}
