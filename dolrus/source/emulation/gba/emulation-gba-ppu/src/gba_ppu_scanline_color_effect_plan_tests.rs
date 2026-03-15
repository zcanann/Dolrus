use emulation_gba_io::{GbaBackgroundId, GbaIoRegisterBank};

use crate::{GbaPpuController, GbaPpuScanlineColorEffectPlan, GbaPpuScanlineCompositingCandidate};

#[test]
fn builds_alpha_target_2_fallback_chain_for_segment_candidates_and_object_pixels() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x1F00)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background0, 0x0003)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background1, 0x0001)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background2, 0x0002)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background3, 0x0000)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x265B)
        .unwrap();
    ppu_controller
        .write_blend_alpha_coefficients(&mut register_bank, 0x0808)
        .unwrap();
    ppu_controller
        .write_brightness_coefficient(&mut register_bank, 0x000C)
        .unwrap();

    let color_effect_plan = ppu_controller
        .prepare_scanline_color_effect_plan(&register_bank)
        .unwrap();
    let full_segment = color_effect_plan.segments()[0];

    assert_eq!(color_effect_plan.scanline(), 0);
    assert_eq!(color_effect_plan.blend_effect(), emulation_gba_io::GbaBlendEffect::Alpha);
    assert!(color_effect_plan.alpha_effect_active());
    assert_eq!(
        color_effect_plan
            .blend_alpha_coefficients()
            .target_1_coefficient(),
        8
    );
    assert_eq!(
        color_effect_plan
            .blend_alpha_coefficients()
            .target_2_coefficient(),
        8
    );
    assert_eq!(
        color_effect_plan
            .brightness_coefficient()
            .effective_coefficient(),
        12
    );

    assert_eq!(full_segment.candidate_count(), 5);
    assert_eq!(
        full_segment
            .candidate(0)
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background3
    );
    assert_eq!(
        full_segment
            .candidate(1)
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background1
    );
    assert_eq!(
        full_segment
            .candidate(2)
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background2
    );
    assert_eq!(
        full_segment
            .candidate(3)
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background0
    );
    assert!(full_segment.candidate(4).unwrap().backdrop_layer().is_some());

    assert_eq!(full_segment.alpha_target_2_candidate_index(0), Some(1));
    assert_eq!(
        full_segment
            .alpha_target_2_candidate(0)
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background1
    );
    assert_eq!(full_segment.alpha_target_2_candidate_index(1), Some(2));
    assert_eq!(
        full_segment
            .alpha_target_2_candidate(1)
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background2
    );
    assert_eq!(full_segment.alpha_target_2_candidate_index(2), None);
    assert_eq!(full_segment.alpha_target_2_candidate_index(3), Some(4));
    assert_eq!(
        full_segment.alpha_target_2_candidate(3),
        Some(GbaPpuScanlineCompositingCandidate::Backdrop(
            full_segment
                .backdrop_candidate()
                .unwrap()
                .backdrop_layer()
                .unwrap()
        ))
    );
    assert_eq!(full_segment.alpha_target_2_candidate_index(4), None);

    assert!(full_segment.objects_visible());
    assert!(full_segment.object_target_1_color_effect_enabled());
    assert_eq!(full_segment.object_alpha_target_2_candidate_index(), Some(1));
    assert_eq!(
        full_segment
            .object_alpha_target_2_candidate()
            .unwrap()
            .background_layer()
            .unwrap()
            .background_id(),
        GbaBackgroundId::Background1
    );
}

#[test]
fn treats_pass_through_alpha_coefficients_as_no_target_2_work() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x1F00)
        .unwrap();
    ppu_controller
        .write_background_control(&mut register_bank, GbaBackgroundId::Background0, 0x0000)
        .unwrap();
    ppu_controller
        .write_blend_control(&mut register_bank, 0x2141)
        .unwrap();
    ppu_controller
        .write_blend_alpha_coefficients(&mut register_bank, 0x0010)
        .unwrap();

    let color_effect_plan = GbaPpuScanlineColorEffectPlan::from_register_bank(&register_bank);
    let full_segment = color_effect_plan.segment_containing_pixel(120).unwrap();

    assert_eq!(color_effect_plan.blend_effect(), emulation_gba_io::GbaBlendEffect::Alpha);
    assert!(!color_effect_plan.alpha_effect_active());
    assert_eq!(
        color_effect_plan
            .blend_alpha_coefficients()
            .target_1_coefficient(),
        0x10
    );
    assert_eq!(
        color_effect_plan
            .blend_alpha_coefficients()
            .target_2_coefficient(),
        0
    );
    assert_eq!(full_segment.alpha_target_2_candidate_index(0), None);
    assert_eq!(full_segment.alpha_target_2_candidate_index(1), None);
    assert_eq!(full_segment.object_alpha_target_2_candidate_index(), None);
}
