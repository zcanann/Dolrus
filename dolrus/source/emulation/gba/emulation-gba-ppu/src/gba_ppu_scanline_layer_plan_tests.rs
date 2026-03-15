use emulation_gba_io::{
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaBackgroundId, GbaBackgroundOffsetAxis, GbaIoRegisterBank, GbaWindowAxis, GbaWindowControlRegion, GbaWindowId,
};

use crate::{GbaPpuBackgroundRenderKind, GbaPpuController};

#[test]
fn builds_per_segment_background_layer_metadata_from_visibility_and_background_state() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0xF701)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background0, 0x0182)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background1, 0x0441)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background2, 0xE204)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal, 0x0034)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Vertical, 0x00AB)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background1, GbaBackgroundOffsetAxis::Horizontal, 0x01CD)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background1, GbaBackgroundOffsetAxis::Vertical, 0x0123)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Horizontal, 0x01F0)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Vertical, 0x00EE)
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
            0x0010,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_parameter(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundParameterComponent::Pc,
            0xFFF0,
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
            0x0456,
        )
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
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x3124)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x05B6)
        .unwrap();
    register_bank.set_vertical_count_value(20);

    let layer_plan = ppu_controller
        .prepare_scanline_layer_plan(&register_bank)
        .unwrap();
    let affine_background = ppu_controller
        .prepare_scanline(&register_bank)
        .unwrap()
        .affine_background(GbaAffineBackgroundId::Background2);

    assert_eq!(layer_plan.scanline(), 20);
    assert_eq!(layer_plan.segment_count(), 5);

    let outside_segment = layer_plan.segments()[0];
    assert_eq!(outside_segment.control_region(), GbaWindowControlRegion::OutsideWindow);
    assert!(!outside_segment.objects_visible());
    let outside_background_2 = outside_segment
        .background_layer(GbaBackgroundId::Background2)
        .unwrap();
    assert_eq!(outside_background_2.render_kind(), GbaPpuBackgroundRenderKind::Affine);
    assert_eq!(outside_background_2.priority(), 0);
    assert_eq!(outside_background_2.horizontal_offset().pixel_offset(), 0x01F0);
    assert_eq!(outside_background_2.vertical_offset().pixel_offset(), 0x00EE);
    assert!(outside_background_2.target_1_color_effect_enabled());
    assert!(outside_background_2.target_2_color_effect_enabled());
    assert!(outside_background_2.uses_variant_palette());
    assert_eq!(
        affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pc)
            .signed_value(),
        -16
    );
    assert_eq!(
        ppu_controller
            .read_affine_background_reference(&register_bank, GbaAffineBackgroundId::Background2, GbaAffineBackgroundReferenceAxis::X)
            .unwrap()
            .raw_register_value(),
        0x0123_4567
    );
    assert_eq!(outside_segment.backdrop_layer().uses_variant_palette(), true);

    let window_1_segment = layer_plan.segments()[1];
    let window_1_background_0 = window_1_segment
        .background_layer(GbaBackgroundId::Background0)
        .unwrap();
    let window_1_background_2 = window_1_segment
        .background_layer(GbaBackgroundId::Background2)
        .unwrap();
    assert_eq!(window_1_segment.control_region(), GbaWindowControlRegion::Window1);
    assert!(window_1_segment.objects_visible());
    assert_eq!(window_1_background_0.render_kind(), GbaPpuBackgroundRenderKind::Text);
    assert_eq!(window_1_background_0.priority(), 2);
    assert_eq!(window_1_background_0.horizontal_offset().pixel_offset(), 0x0034);
    assert_eq!(window_1_background_0.vertical_offset().pixel_offset(), 0x00AB);
    assert!(!window_1_background_0.target_1_color_effect_enabled());
    assert!(!window_1_background_0.target_2_color_effect_enabled());
    assert!(!window_1_background_0.uses_variant_palette());
    assert!(!window_1_background_2.target_1_color_effect_enabled());
    assert!(!window_1_background_2.uses_variant_palette());

    let window_0_segment = layer_plan.segment_containing_pixel(75).unwrap();
    let window_0_background_1 = window_0_segment
        .background_layer(GbaBackgroundId::Background1)
        .unwrap();
    assert_eq!(window_0_segment.control_region(), GbaWindowControlRegion::Window0);
    assert!(!window_0_segment.objects_visible());
    assert_eq!(window_0_background_1.render_kind(), GbaPpuBackgroundRenderKind::Text);
    assert_eq!(window_0_background_1.priority(), 1);
    assert_eq!(window_0_background_1.horizontal_offset().pixel_offset(), 0x01CD);
    assert_eq!(window_0_background_1.vertical_offset().pixel_offset(), 0x0123);
    assert!(window_0_background_1.target_1_color_effect_enabled());
    assert!(!window_0_background_1.target_2_color_effect_enabled());
    assert!(window_0_background_1.uses_variant_palette());
    assert!(
        window_0_segment
            .background_layer(GbaBackgroundId::Background2)
            .is_none()
    );
    assert!(window_0_segment.backdrop_layer().uses_variant_palette());
}

#[test]
fn resolves_bitmap_mode_layer_kind_and_filters_unsupported_backgrounds() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x0F04)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background2, 0x0003)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Horizontal, 0x0012)
        .unwrap();
    ppu_controller
        .write_background_offset(&mut register_bank, GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Vertical, 0x0034)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x00A4)
        .unwrap();

    let layer_plan = ppu_controller
        .prepare_scanline_layer_plan(&register_bank)
        .unwrap();
    let full_segment = layer_plan.segments()[0];
    let background_2 = full_segment
        .background_layer(GbaBackgroundId::Background2)
        .unwrap();

    assert_eq!(layer_plan.segment_count(), 1);
    assert_eq!(layer_plan.blend_effect(), emulation_gba_io::GbaBlendEffect::Brighten);
    assert!(
        full_segment
            .background_layer(GbaBackgroundId::Background0)
            .is_none()
    );
    assert!(
        full_segment
            .background_layer(GbaBackgroundId::Background1)
            .is_none()
    );
    assert!(
        full_segment
            .background_layer(GbaBackgroundId::Background3)
            .is_none()
    );
    assert_eq!(background_2.render_kind(), GbaPpuBackgroundRenderKind::BitmapMode4);
    assert_eq!(background_2.priority(), 3);
    assert_eq!(background_2.horizontal_offset().pixel_offset(), 0x0012);
    assert_eq!(background_2.vertical_offset().pixel_offset(), 0x0034);
    assert!(background_2.target_1_color_effect_enabled());
    assert!(background_2.uses_variant_palette());
    assert!(full_segment.backdrop_layer().uses_variant_palette());
}
