use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuController, GbaPpuScanlineOutput};

#[test]
fn resolves_mode_0_scanline_output_through_the_unified_dispatch_surface() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    write_display_control(&ppu_controller, &mut memory_map, 0x0000);
    write_backdrop_color(&mut memory_map, 0x1234);

    let scanline_output = ppu_controller.resolve_scanline_output(&memory_map).unwrap();

    assert!(matches!(scanline_output, GbaPpuScanlineOutput::Mode0(_)));
    assert_eq!(scanline_output.display_mode(), 0);
    assert_eq!(scanline_output.scanline(), 0);
    assert_eq!(scanline_output.color(0), Some(GbaPpuColor::new(0x1234)));
}

#[test]
fn resolves_mode_2_scanline_output_through_the_unified_dispatch_surface() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    write_display_control(&ppu_controller, &mut memory_map, 0x0002);
    write_backdrop_color(&mut memory_map, 0x4567);

    let scanline_output = ppu_controller.resolve_scanline_output(&memory_map).unwrap();

    assert!(matches!(scanline_output, GbaPpuScanlineOutput::Mode2(_)));
    assert_eq!(scanline_output.display_mode(), 2);
    assert_eq!(scanline_output.color(0), Some(GbaPpuColor::new(0x4567)));
}

#[test]
fn preserves_the_active_bitmap_display_mode_in_the_unified_dispatch_surface() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    write_display_control(&ppu_controller, &mut memory_map, 0x0005);
    write_backdrop_color(&mut memory_map, 0x6B5A);

    let scanline_output = ppu_controller.resolve_scanline_output(&memory_map).unwrap();

    assert!(matches!(scanline_output, GbaPpuScanlineOutput::Mode5(_)));
    assert_eq!(scanline_output.display_mode(), 5);
    assert_eq!(scanline_output.color(0), Some(GbaPpuColor::new(0x6B5A)));
}

#[test]
fn forced_blank_unified_dispatch_returns_white_pixels_while_preserving_the_active_display_mode() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    write_display_control(&ppu_controller, &mut memory_map, 0x0085);
    write_backdrop_color(&mut memory_map, 0x1234);
    memory_map.write_video_ram_halfword(0, 0x6B5A).unwrap();

    let scanline_output = ppu_controller.resolve_scanline_output(&memory_map).unwrap();

    assert!(matches!(scanline_output, GbaPpuScanlineOutput::Mode5(_)));
    assert_eq!(scanline_output.display_mode(), 5);
    assert_eq!(scanline_output.scanline(), 0);
    assert_eq!(scanline_output.color(0), Some(GbaPpuColor::new(0x7FFF)));
}

#[test]
fn direct_scanline_color_writer_matches_mode_0_unified_dispatch_colors() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, 0x0300)?;
            ppu_controller.write_background_control(register_bank, emulation_gba_io::GbaBackgroundId::Background0, 0x0400)?;
            ppu_controller.write_background_control(register_bank, emulation_gba_io::GbaBackgroundId::Background1, 0x0501)?;
            ppu_controller.write_blend_control(register_bank, 0x0241)?;
            ppu_controller.write_blend_alpha_coefficients(register_bank, 0x0808)?;
            Ok(())
        })
        .unwrap();
    write_backdrop_color(&mut memory_map, 0x4210);
    memory_map.write_palette_entry(1, 0x001F).unwrap();
    memory_map.write_palette_entry(2, 0x03E0).unwrap();
    memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
    memory_map.write_video_ram_halfword(0x2800, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();
    memory_map.write_video_ram_halfword(0x0020, 0x0002).unwrap();

    let register_bank = memory_map.io_register_bank().unwrap();
    let scanline_output = ppu_controller.resolve_scanline_output(&memory_map).unwrap();
    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut expected_colors = [GbaPpuColor::new(0); 240];

    ppu_controller
        .write_scanline_colors_from_register_bank(register_bank, &memory_map, 0, &mut written_colors)
        .unwrap();
    scanline_output.write_colors_into(&mut expected_colors);

    assert_eq!(written_colors, expected_colors);
}

#[test]
fn direct_scanline_color_writer_matches_mode_1_unified_dispatch_colors() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    write_display_control(&ppu_controller, &mut memory_map, 0x0001);
    write_backdrop_color(&mut memory_map, 0x1CE7);

    let register_bank = memory_map.io_register_bank().unwrap();
    let scanline_output = ppu_controller.resolve_scanline_output(&memory_map).unwrap();
    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut expected_colors = [GbaPpuColor::new(0); 240];

    ppu_controller
        .write_scanline_colors_from_register_bank(register_bank, &memory_map, 0, &mut written_colors)
        .unwrap();
    scanline_output.write_colors_into(&mut expected_colors);

    assert_eq!(written_colors, expected_colors);
}

#[test]
fn direct_scanline_color_writer_matches_mode_2_unified_dispatch_colors() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    write_display_control(&ppu_controller, &mut memory_map, 0x0002);
    write_backdrop_color(&mut memory_map, 0x5AD6);

    let register_bank = memory_map.io_register_bank().unwrap();
    let scanline_output = ppu_controller.resolve_scanline_output(&memory_map).unwrap();
    let mut written_colors = [GbaPpuColor::new(0); 240];
    let mut expected_colors = [GbaPpuColor::new(0); 240];

    ppu_controller
        .write_scanline_colors_from_register_bank(register_bank, &memory_map, 0, &mut written_colors)
        .unwrap();
    scanline_output.write_colors_into(&mut expected_colors);

    assert_eq!(written_colors, expected_colors);
}

#[test]
fn reports_invalid_display_modes_from_the_unified_dispatch_surface() {
    let ppu_controller = GbaPpuController::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    write_display_control(&ppu_controller, &mut memory_map, 0x0006);

    let scanline_output_error = ppu_controller.resolve_scanline_output(&memory_map).unwrap_err();

    assert_eq!(scanline_output_error.message(), "gba ppu scanline output does not support display mode 6");
}

fn write_backdrop_color(
    memory_map: &mut GbaMemoryMap,
    color_value: u16,
) {
    memory_map.write_palette_entry(0, color_value).unwrap();
}

fn write_display_control(
    ppu_controller: &GbaPpuController,
    memory_map: &mut GbaMemoryMap,
    display_control_value: u16,
) {
    memory_map
        .with_io_register_bank_mut(|register_bank| {
            ppu_controller.write_display_control(register_bank, display_control_value)?;
            Ok(())
        })
        .unwrap();
}
