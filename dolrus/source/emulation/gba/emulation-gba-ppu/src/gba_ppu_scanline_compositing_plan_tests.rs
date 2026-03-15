use emulation_gba_io::{
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaBackgroundId, GbaIoRegisterBank, GbaWindowAxis, GbaWindowControlRegion, GbaWindowId,
};

use crate::{GbaPpuController, GbaPpuScanlineCompositingCandidate};

#[test]
fn sorts_visible_background_candidates_by_priority_then_background_id_before_backdrop() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x0F00)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background0, 0x0002)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background1, 0x0001)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background2, 0x0001)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background3, 0x0000)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x00AA)
        .unwrap();

    let compositing_plan = ppu_controller
        .prepare_scanline_compositing_plan(&register_bank)
        .unwrap();

    assert_eq!(compositing_plan.scanline(), 0);
    assert_eq!(compositing_plan.blend_effect(), emulation_gba_io::GbaBlendEffect::Brighten);
    assert_eq!(compositing_plan.segment_count(), 1);

    let segment = compositing_plan.segments()[0];
    let background_3 = segment.candidate(0).unwrap().background_layer().unwrap();
    let background_1 = segment.candidate(1).unwrap().background_layer().unwrap();
    let background_2 = segment.candidate(2).unwrap().background_layer().unwrap();
    let background_0 = segment.candidate(3).unwrap().background_layer().unwrap();
    let backdrop = segment.candidate(4).unwrap().backdrop_layer().unwrap();

    assert_eq!(segment.candidate_count(), 5);
    assert_eq!(segment.frontmost_candidate(), segment.candidate(0));
    assert_eq!(background_3.background_id(), GbaBackgroundId::Background3);
    assert_eq!(background_1.background_id(), GbaBackgroundId::Background1);
    assert_eq!(background_2.background_id(), GbaBackgroundId::Background2);
    assert_eq!(background_0.background_id(), GbaBackgroundId::Background0);
    assert!(segment.candidate(4).unwrap().backdrop_layer().is_some());
    assert!(segment.candidate(0).unwrap().uses_variant_palette());
    assert!(segment.candidate(1).unwrap().uses_variant_palette());
    assert!(!segment.candidate(2).unwrap().uses_variant_palette());
    assert!(!segment.candidate(3).unwrap().uses_variant_palette());
    assert!(backdrop.uses_variant_palette());
}

#[test]
fn respects_window_visibility_when_building_segment_candidates_and_keeps_backdrop_fallback() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x2300)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background0, 0x0000)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background1, 0x0001)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, 0x1464)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, 0x0020)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x0022)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x00A2)
        .unwrap();
    register_bank.set_vertical_count_value(10);

    let compositing_plan = ppu_controller
        .prepare_scanline_compositing_plan(&register_bank)
        .unwrap();

    assert_eq!(compositing_plan.segment_count(), 3);

    let leading_outside_segment = compositing_plan.segments()[0];
    let window_segment = compositing_plan.segment_containing_pixel(50).unwrap();
    let trailing_outside_segment = compositing_plan.segments()[2];

    assert_eq!(leading_outside_segment.control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(leading_outside_segment.candidate_count(), 1);
    assert_eq!(
        leading_outside_segment.backdrop_candidate(),
        Some(GbaPpuScanlineCompositingCandidate::Backdrop(
            leading_outside_segment
                .backdrop_candidate()
                .unwrap()
                .backdrop_layer()
                .unwrap()
        ))
    );
    assert!(
        !leading_outside_segment
            .backdrop_candidate()
            .unwrap()
            .uses_variant_palette()
    );

    assert_eq!(window_segment.control_region(), GbaWindowControlRegion::Window0);
    assert_eq!(window_segment.candidate_count(), 2);
    assert_eq!(
        window_segment
            .frontmost_candidate()
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background1
    );
    assert!(
        window_segment
            .frontmost_candidate()
            .unwrap()
            .uses_variant_palette()
    );
    assert!(
        window_segment
            .backdrop_candidate()
            .unwrap()
            .uses_variant_palette()
    );
    assert!(!window_segment.objects_visible());

    assert_eq!(trailing_outside_segment.control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(trailing_outside_segment.candidate_count(), 1);
    assert!(
        trailing_outside_segment
            .backdrop_candidate()
            .unwrap()
            .backdrop_layer()
            .is_some()
    );
}
