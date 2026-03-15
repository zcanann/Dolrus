use emulation_gba_io::{
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaBackgroundId, GbaColorEffectTarget, GbaIoRegisterBank, GbaWindowAxis,
    GbaWindowControlRegion, GbaWindowId,
};

use crate::{GbaPpuController, GbaPpuScanlineVisibility};

#[test]
fn resolves_per_segment_visibility_and_color_effect_eligibility_from_window_controls() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0xF700)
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
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x1522)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x3104)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x2472)
        .unwrap();
    register_bank.set_vertical_count_value(20);

    let scanline_visibility = ppu_controller
        .prepare_scanline_visibility(&register_bank)
        .unwrap();

    assert_eq!(scanline_visibility.scanline(), 20);
    assert_eq!(scanline_visibility.segment_count(), 5);
    assert!(scanline_visibility.preparation().object_window_enabled());
    assert_eq!(
        scanline_visibility
            .preparation()
            .object_window_control()
            .raw_value(),
        0x31
    );

    let segments = scanline_visibility.segments();

    assert_eq!(segments[0].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(segments[0].window_control().raw_value(), 0x04);
    assert!(!segments[0].background_visible(GbaBackgroundId::Background0));
    assert!(!segments[0].background_visible(GbaBackgroundId::Background1));
    assert!(segments[0].background_visible(GbaBackgroundId::Background2));
    assert!(!segments[0].objects_visible());
    assert!(!segments[0].color_effects_enabled());
    assert!(!segments[0].target_1_color_effect_enabled(GbaColorEffectTarget::Backdrop));

    assert_eq!(segments[1].control_region(), GbaWindowControlRegion::Window1);
    assert_eq!(segments[1].window_control().raw_value(), 0x15);
    assert!(segments[1].background_visible(GbaBackgroundId::Background0));
    assert!(!segments[1].background_visible(GbaBackgroundId::Background1));
    assert!(segments[1].background_visible(GbaBackgroundId::Background2));
    assert!(segments[1].objects_visible());
    assert!(!segments[1].color_effects_enabled());
    assert!(!segments[1].target_1_color_effect_enabled(GbaColorEffectTarget::Object));

    assert_eq!(segments[2].control_region(), GbaWindowControlRegion::Window0);
    assert_eq!(segments[2].window_control().raw_value(), 0x22);
    assert!(!segments[2].background_visible(GbaBackgroundId::Background0));
    assert!(segments[2].background_visible(GbaBackgroundId::Background1));
    assert!(!segments[2].background_visible(GbaBackgroundId::Background2));
    assert!(!segments[2].objects_visible());
    assert!(segments[2].backdrop_visible());
    assert!(segments[2].color_effects_enabled());
    assert!(segments[2].target_1_color_effect_enabled(GbaColorEffectTarget::Background1));
    assert!(!segments[2].target_1_color_effect_enabled(GbaColorEffectTarget::Object));
    assert!(!segments[2].target_2_color_effect_enabled(GbaColorEffectTarget::Background2));
    assert!(segments[2].target_1_color_effect_enabled(GbaColorEffectTarget::Backdrop));
    assert!(segments[2].target_2_color_effect_enabled(GbaColorEffectTarget::Backdrop));

    let window_0_segment = scanline_visibility.segment_containing_pixel(75).unwrap();
    assert_eq!(window_0_segment.control_region(), GbaWindowControlRegion::Window0);
    assert!(window_0_segment.background_visible(GbaBackgroundId::Background1));
}

#[test]
fn falls_back_to_full_visibility_segment_and_still_applies_display_mode_limits() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x1F03)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x00A5)
        .unwrap();

    let scanline_visibility = GbaPpuScanlineVisibility::from_register_bank(&register_bank);

    assert_eq!(scanline_visibility.segment_count(), 1);
    assert!(!scanline_visibility.preparation().windowing_enabled());

    let full_scanline_segment = scanline_visibility.segments()[0];
    assert_eq!(full_scanline_segment.start_pixel(), 0);
    assert_eq!(full_scanline_segment.end_pixel(), 240);
    assert_eq!(full_scanline_segment.control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(full_scanline_segment.window_control().raw_value(), 0x3F);
    assert!(!full_scanline_segment.background_visible(GbaBackgroundId::Background0));
    assert!(!full_scanline_segment.background_visible(GbaBackgroundId::Background1));
    assert!(full_scanline_segment.background_visible(GbaBackgroundId::Background2));
    assert!(!full_scanline_segment.background_visible(GbaBackgroundId::Background3));
    assert!(full_scanline_segment.objects_visible());
    assert!(full_scanline_segment.color_effects_enabled());
    assert!(!full_scanline_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Background0));
    assert!(full_scanline_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Background2));
    assert!(!full_scanline_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Object));
    assert!(full_scanline_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Backdrop));
    assert!(scanline_visibility.segment_containing_pixel(239).is_some());
    assert!(scanline_visibility.segment_containing_pixel(240).is_none());
}
