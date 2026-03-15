use emulation_gba_io::{
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaBackgroundId, GbaBackgroundOffsetAxis, GbaBlendEffect, GbaColorEffectTarget, GbaIoRegisterBank,
    GbaWindowControlRegion, GbaWindowId,
};

use crate::GbaPpuController;

#[test]
fn prepares_window_activity_and_effective_ranges_for_the_active_scanline() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0xE000)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, emulation_gba_io::GbaWindowAxis::Horizontal, 0xFA05)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, emulation_gba_io::GbaWindowAxis::Vertical, 0x6432)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, emulation_gba_io::GbaWindowAxis::Horizontal, 0xF00A)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, emulation_gba_io::GbaWindowAxis::Vertical, 0x0A1E)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x1F3F)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x2A15)
        .unwrap();
    ppu_controller
        .write_mosaic_control(&mut register_bank, 0x3210)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x2145)
        .unwrap();
    ppu_controller
        .write_blend_alpha_coefficients(&mut register_bank, 0x1F1F)
        .unwrap();
    ppu_controller
        .write_brightness_coefficient(&mut register_bank, 0x001F)
        .unwrap();
    register_bank.set_vertical_count_value(20);

    let scanline_preparation = ppu_controller.prepare_scanline(&register_bank).unwrap();
    let window_0 = scanline_preparation.window(GbaWindowId::Window0);
    let window_1 = scanline_preparation.window(GbaWindowId::Window1);

    assert_eq!(scanline_preparation.scanline(), 20);
    assert!(scanline_preparation.windowing_enabled());
    assert!(scanline_preparation.object_window_enabled());

    assert!(window_0.display_enabled());
    assert!(window_0.vertical_active());
    assert!(window_0.active_on_scanline());
    assert_eq!(window_0.control().raw_value(), 0x3F);
    assert_eq!(window_0.horizontal_range().start_pixel(), 0);
    assert_eq!(window_0.horizontal_range().end_pixel(), 5);
    assert!(!window_0.horizontal_range().wraps());
    assert!(window_0.horizontal_range().contains_pixel(4));
    assert!(!window_0.horizontal_range().contains_pixel(5));

    assert!(window_1.display_enabled());
    assert!(window_1.vertical_active());
    assert!(window_1.active_on_scanline());
    assert_eq!(window_1.control().raw_value(), 0x1F);
    assert_eq!(window_1.horizontal_range().start_pixel(), 240);
    assert_eq!(window_1.horizontal_range().end_pixel(), 10);
    assert!(window_1.horizontal_range().wraps());
    assert!(window_1.horizontal_range().contains_pixel(0));
    assert!(window_1.horizontal_range().contains_pixel(9));
    assert!(!window_1.horizontal_range().contains_pixel(10));
    assert!(!window_1.horizontal_range().contains_pixel(239));

    let outside_window_control = scanline_preparation.window_control(GbaWindowControlRegion::OutsideWindow);
    let object_window_control = scanline_preparation.window_control(GbaWindowControlRegion::ObjectWindow);
    assert_eq!(outside_window_control.raw_value(), 0x15);
    assert_eq!(object_window_control.raw_value(), 0x2A);

    let mosaic_control = scanline_preparation.mosaic_control();
    assert_eq!(mosaic_control.background_vertical_span(), 2);
    assert_eq!(mosaic_control.object_vertical_span(), 4);

    let blend_control = scanline_preparation.blend_control();
    assert_eq!(blend_control.effect(), GbaBlendEffect::Alpha);
    assert!(blend_control.target_1_enabled(GbaColorEffectTarget::Background0));
    assert!(blend_control.target_2_enabled(GbaColorEffectTarget::Backdrop));

    let blend_alpha = scanline_preparation.blend_alpha_coefficients();
    assert_eq!(blend_alpha.target_1_coefficient(), 0x10);
    assert_eq!(blend_alpha.target_2_coefficient(), 0x10);
    assert_eq!(
        scanline_preparation
            .brightness_coefficient()
            .effective_coefficient(),
        0x10
    );
}

#[test]
fn falls_back_to_full_visibility_when_windowing_is_disabled() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x1F00)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)
        .unwrap();

    let scanline_preparation = ppu_controller.prepare_scanline(&register_bank).unwrap();
    let default_window_control = scanline_preparation.default_window_control();

    assert!(!scanline_preparation.windowing_enabled());
    assert_eq!(default_window_control.raw_value(), 0x3F);
    assert!(default_window_control.background_enabled(GbaBackgroundId::Background0));
    assert!(default_window_control.background_enabled(GbaBackgroundId::Background1));
    assert!(default_window_control.background_enabled(GbaBackgroundId::Background2));
    assert!(default_window_control.background_enabled(GbaBackgroundId::Background3));
    assert!(default_window_control.objects_enabled());
    assert!(default_window_control.color_effects_enabled());
}

#[test]
fn reports_background_rendering_availability_for_each_display_mode() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x0F01)
        .unwrap();

    let mode_1_preparation = ppu_controller.prepare_scanline(&register_bank).unwrap();
    assert!(mode_1_preparation.background_rendering_enabled(GbaBackgroundId::Background0));
    assert!(mode_1_preparation.background_rendering_enabled(GbaBackgroundId::Background1));
    assert!(mode_1_preparation.background_rendering_enabled(GbaBackgroundId::Background2));
    assert!(!mode_1_preparation.background_rendering_enabled(GbaBackgroundId::Background3));

    ppu_controller
        .write_display_control(&mut register_bank, 0x0F05)
        .unwrap();

    let mode_5_preparation = ppu_controller.prepare_scanline(&register_bank).unwrap();
    assert!(!mode_5_preparation.background_rendering_enabled(GbaBackgroundId::Background0));
    assert!(!mode_5_preparation.background_rendering_enabled(GbaBackgroundId::Background1));
    assert!(mode_5_preparation.background_rendering_enabled(GbaBackgroundId::Background2));
    assert!(!mode_5_preparation.background_rendering_enabled(GbaBackgroundId::Background3));
}

#[test]
fn snapshots_background_control_scroll_and_affine_state_for_later_scanline_work() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background0, 0x8281)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background2, 0xE203)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal, 0x0134)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Vertical, 0x00AB)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Horizontal, 0x01CD)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Vertical, 0x01EF)
        .unwrap();
    ppu_controller
        .write_affine_background_parameter(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundParameterComponent::Pa,
            0x0100,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_parameter(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundParameterComponent::Pb,
            0xFF80,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_parameter(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundParameterComponent::Pc,
            0x0020,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_parameter(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundParameterComponent::Pd,
            0x0080,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::X,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
            0x4567,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::X,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::High,
            0x0123,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::Y,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
            0x89AB,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::Y,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::High,
            0x0FED,
        )
        .unwrap();

    let scanline_preparation = ppu_controller.prepare_scanline(&register_bank).unwrap();
    let affine_background = scanline_preparation.affine_background(GbaAffineBackgroundId::Background2);

    assert_eq!(
        scanline_preparation
            .background_control(GbaBackgroundId::Background0)
            .priority(),
        1
    );
    assert!(
        scanline_preparation
            .background_control(GbaBackgroundId::Background0)
            .uses_256_color_tiles()
    );
    assert_eq!(
        scanline_preparation
            .background_control(GbaBackgroundId::Background2)
            .screen_base_block(),
        2
    );
    assert!(
        scanline_preparation
            .background_control(GbaBackgroundId::Background2)
            .wraparound_enabled()
    );
    assert_eq!(
        scanline_preparation
            .background_offset(GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal)
            .pixel_offset(),
        0x0134
    );
    assert_eq!(
        scanline_preparation
            .background_offset(GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Vertical)
            .pixel_offset(),
        0x00AB
    );
    assert_eq!(
        scanline_preparation
            .background_offset(GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Horizontal)
            .pixel_offset(),
        0x01CD
    );
    assert_eq!(
        affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pb)
            .signed_value(),
        -128
    );
    assert_eq!(
        affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pc)
            .signed_value(),
        32
    );
    assert_eq!(
        ppu_controller
            .read_affine_background_reference(&register_bank, GbaAffineBackgroundId::Background2, GbaAffineBackgroundReferenceAxis::X)
            .unwrap()
            .raw_register_value(),
        0x0123_4567
    );
    assert_eq!(
        affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::X)
            .raw_register_value(),
        0x0123_4567
    );
    assert_eq!(
        ppu_controller
            .read_affine_background_reference(&register_bank, GbaAffineBackgroundId::Background2, GbaAffineBackgroundReferenceAxis::Y)
            .unwrap()
            .raw_register_value(),
        0x0FED_89AB
    );
    assert_eq!(
        affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::Y)
            .raw_register_value(),
        0x0FED_89AB
    );
}
