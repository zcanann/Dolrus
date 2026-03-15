use emulation_gba_io::{GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaIoRegisterBank, GbaWindowAxis, GbaWindowControlRegion, GbaWindowId};

use crate::{GbaPpuColor, GbaPpuController, GbaPpuScanlineBackdropPlan};

#[test]
fn resolves_per_segment_backdrop_colors_from_palette_entry_zero_and_window_color_effect_state() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x6000)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, GbaWindowAxis::Horizontal, 0x14DC)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, GbaWindowAxis::Vertical, 0x0A1E)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, 0x3264)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, 0x0A1E)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x0020)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x00A0)
        .unwrap();
    ppu_controller
        .write_brightness_coefficient(&mut register_bank, 0x0008)
        .unwrap();
    register_bank.set_vertical_count_value(20);

    let backdrop_plan = ppu_controller
        .prepare_scanline_backdrop_plan(&register_bank, 0x4210)
        .unwrap();
    let segments = backdrop_plan.segments();

    assert_eq!(backdrop_plan.scanline(), 20);
    assert_eq!(backdrop_plan.segment_count(), 5);
    assert_eq!(backdrop_plan.normal_backdrop_color(), GbaPpuColor::new(0x4210));
    assert_eq!(backdrop_plan.variant_backdrop_color(), GbaPpuColor::new(0x5EF7));

    assert_eq!(segments[0].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert!(!segments[0].backdrop_uses_variant_color());
    assert_eq!(segments[0].backdrop_color(), GbaPpuColor::new(0x4210));

    assert_eq!(segments[1].control_region(), GbaWindowControlRegion::Window1);
    assert!(!segments[1].backdrop_uses_variant_color());
    assert_eq!(segments[1].backdrop_color(), GbaPpuColor::new(0x4210));

    assert_eq!(segments[2].control_region(), GbaWindowControlRegion::Window0);
    assert!(segments[2].backdrop_uses_variant_color());
    assert_eq!(segments[2].backdrop_color(), GbaPpuColor::new(0x5EF7));

    assert_eq!(segments[3].control_region(), GbaWindowControlRegion::Window1);
    assert!(!segments[3].backdrop_uses_variant_color());
    assert_eq!(segments[3].backdrop_color(), GbaPpuColor::new(0x4210));

    assert_eq!(segments[4].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert!(!segments[4].backdrop_uses_variant_color());
    assert_eq!(segments[4].backdrop_color(), GbaPpuColor::new(0x4210));
    assert_eq!(
        backdrop_plan
            .segment_containing_pixel(75)
            .unwrap()
            .backdrop_color(),
        GbaPpuColor::new(0x5EF7)
    );
}

#[test]
fn keeps_backdrop_on_the_normal_palette_when_alpha_blending_is_selected() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x1F00)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x0060)
        .unwrap();
    ppu_controller
        .write_blend_alpha_coefficients(&mut register_bank, 0x0808)
        .unwrap();
    ppu_controller
        .write_brightness_coefficient(&mut register_bank, 0x0008)
        .unwrap();

    let backdrop_plan = GbaPpuScanlineBackdropPlan::from_register_bank(&register_bank, 0x4210);
    let full_segment = backdrop_plan.segment_containing_pixel(120).unwrap();

    assert_eq!(backdrop_plan.blend_effect(), emulation_gba_io::GbaBlendEffect::Alpha);
    assert_eq!(backdrop_plan.normal_backdrop_color(), GbaPpuColor::new(0x4210));
    assert_eq!(backdrop_plan.variant_backdrop_color(), GbaPpuColor::new(0x4210));
    assert!(!full_segment.backdrop_uses_variant_color());
    assert_eq!(full_segment.backdrop_color(), GbaPpuColor::new(0x4210));
}
