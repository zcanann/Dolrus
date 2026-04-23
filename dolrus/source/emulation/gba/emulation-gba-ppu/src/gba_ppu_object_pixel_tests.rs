use emulation_gba_io::{GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaWindowAxis, GbaWindowId};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController, GbaPpuObjectMode};

const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn resolves_frontmost_object_pixels_by_priority_then_oam_index() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1040)?;
            Ok(())
        })
        .unwrap();

    write_object_attributes(&mut memory_map, 0, 0x0000, 0x000C, 0x1400);
    write_object_attributes(&mut memory_map, 1, 0x0000, 0x000C, 0x2001);
    write_object_attributes(&mut memory_map, 2, 0x0000, 0x000C, 0x3002);
    memory_map.write_palette_entry(275, 0x001F).unwrap();
    memory_map.write_palette_entry(292, 0x4210).unwrap();
    memory_map.write_palette_entry(309, 0x56B5).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0030)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0020, 0x0040)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0040, 0x0050)
        .unwrap();

    let object_pixel = ppu_controller
        .resolve_object_pixel(&memory_map, 13)
        .unwrap()
        .unwrap();

    assert_eq!(object_pixel.object_index(), 1);
    assert_eq!(object_pixel.priority(), 0);
    assert_eq!(object_pixel.mode(), GbaPpuObjectMode::Normal);
    assert_eq!(object_pixel.source_x(), 1);
    assert_eq!(object_pixel.source_y(), 0);
    assert_eq!(object_pixel.color(), GbaPpuColor::new(0x4210));
    assert!(!object_pixel.uses_variant_color());
}

#[test]
fn object_pixels_use_two_dimensional_256_color_tiles_and_variant_color() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1000)?;
            ppu_controller.write_blend_control(register_bank, 0x0090)?;
            ppu_controller.write_brightness_coefficient(register_bank, 0x0008)?;
            Ok(())
        })
        .unwrap();

    write_object_attributes(&mut memory_map, 0, 0x2400, 0x0014, 0x0003);
    memory_map.write_palette_entry(265, 0x001F).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0040, 0x0900)
        .unwrap();

    let object_pixel = ppu_controller
        .resolve_object_pixel(&memory_map, 21)
        .unwrap()
        .unwrap();

    assert_eq!(object_pixel.object_index(), 0);
    assert_eq!(object_pixel.priority(), 0);
    assert_eq!(object_pixel.mode(), GbaPpuObjectMode::SemiTransparent);
    assert_eq!(object_pixel.source_x(), 1);
    assert_eq!(object_pixel.source_y(), 0);
    assert_eq!(
        object_pixel.color(),
        GbaPpuColor::new(0x001F).brighten(emulation_gba_io::GbaBrightnessCoefficient::new(0x0008))
    );
    assert!(object_pixel.uses_variant_color());
}

#[test]
fn object_pixels_use_mosaic_anchors_and_current_scanline_state() {
    let mut ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1040)?;
            ppu_controller.write_mosaic_control(register_bank, 0x3300)?;
            ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
            Ok(())
        })
        .unwrap();

    write_object_attributes(&mut memory_map, 0, 0x1000, 0x0005, 0x0000);
    memory_map.write_palette_entry(262, 0x56B5).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0006)
        .unwrap();

    let anchor_pixel = ppu_controller
        .resolve_object_pixel(&memory_map, 6)
        .unwrap()
        .unwrap();
    let repeated_pixel = ppu_controller
        .resolve_object_pixel(&memory_map, 7)
        .unwrap()
        .unwrap();

    assert_eq!(anchor_pixel.source_x(), 0);
    assert_eq!(anchor_pixel.source_y(), 0);
    assert_eq!(anchor_pixel.color(), GbaPpuColor::new(0x56B5));
    assert_eq!(repeated_pixel.source_x(), 0);
    assert_eq!(repeated_pixel.source_y(), 0);
    assert_eq!(repeated_pixel.color(), GbaPpuColor::new(0x56B5));
}

#[test]
fn object_pixels_preserve_adjacent_256_color_tile_row_order_across_the_full_tile_width() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1000)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(256 + palette_index, 0x0200 + palette_index as u16)
            .unwrap();
    }

    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0201)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0002, 0x0403)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0004, 0x0605)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0006, 0x0807)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x2000, 0x0000, 0x0000);

    for pixel in 0..8u16 {
        let object_pixel = ppu_controller
            .resolve_object_pixel(&memory_map, pixel)
            .unwrap()
            .unwrap();

        assert_eq!(object_pixel.source_x(), pixel);
        assert_eq!(object_pixel.source_y(), 0);
        assert_eq!(
            object_pixel.color(),
            GbaPpuColor::new(0x0201 + pixel),
            "pixel {pixel} resolved the wrong 8bpp object tile-row color"
        );
    }
}

#[test]
fn object_pixels_preserve_flipped_256_color_tile_row_order_across_the_full_tile_width() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x1000)?;
            Ok(())
        })
        .unwrap();

    for palette_index in 1..=8usize {
        memory_map
            .write_palette_entry(256 + palette_index, 0x0300 + palette_index as u16)
            .unwrap();
    }

    memory_map
        .write_video_ram_halfword(0x0001_0000, 0x0201)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0002, 0x0403)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0004, 0x0605)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0006, 0x0807)
        .unwrap();
    write_object_attributes(&mut memory_map, 0, 0x2000, 0x1000, 0x0000);

    for pixel in 0..8u16 {
        let object_pixel = ppu_controller
            .resolve_object_pixel(&memory_map, pixel)
            .unwrap()
            .unwrap();
        let expected_palette_index = 8 - usize::from(pixel);

        assert_eq!(object_pixel.source_x(), expected_palette_index as u16 - 1);
        assert_eq!(object_pixel.source_y(), 0);
        assert_eq!(
            object_pixel.color(),
            GbaPpuColor::new(0x0300 + expected_palette_index as u16),
            "pixel {pixel} resolved the wrong flipped 8bpp object tile-row color"
        );
    }
}

#[test]
fn object_pixels_respect_window_object_visibility() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x3040)?;
            ppu_controller.write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, 0x0010)?;
            ppu_controller.write_window_bounds(register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, 0x00A0)?;
            ppu_controller.write_window_control_register(register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x0000)?;
            ppu_controller.write_window_control_register(register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0010)?;
            Ok(())
        })
        .unwrap();

    write_object_attributes(&mut memory_map, 0, 0x0000, 0x4008, 0x0000);
    memory_map.write_palette_entry(263, 0x1234).unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0002, 0x0007)
        .unwrap();
    memory_map
        .write_video_ram_halfword(0x0001_0022, 0x0007)
        .unwrap();

    assert_eq!(ppu_controller.resolve_object_pixel(&memory_map, 12).unwrap(), None);

    let visible_pixel = ppu_controller
        .resolve_object_pixel(&memory_map, 20)
        .unwrap()
        .unwrap();

    assert_eq!(visible_pixel.source_x(), 12);
    assert_eq!(visible_pixel.source_y(), 0);
    assert_eq!(visible_pixel.color(), GbaPpuColor::new(0x1234));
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
