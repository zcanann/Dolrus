use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG3VOFS_OFFSET,
    GBA_IO_REGISTER_BG3X_HI_OFFSET, GBA_IO_REGISTER_BG3X_LO_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET,
    GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_MOSAIC_OFFSET,
    GBA_IO_REGISTER_WIN0H_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaBackgroundId, GbaBackgroundOffsetAxis, GbaBlendEffect, GbaColorEffectTarget, GbaIoRegisterBank, GbaWindowAxis,
    GbaWindowControlRegion, GbaWindowId,
};

use crate::{GbaPpuController, GbaPpuDisplayStatus};

const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn controller_keeps_scanline_workspace_out_of_inline_state() {
    assert!(
        std::mem::size_of::<GbaPpuController>() <= 64,
        "GbaPpuController should not inline the large reusable scanline workspace"
    );
}

#[test]
fn enters_hblank_after_one_visible_hdraw_interval() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_status(&mut register_bank, 0x0010)
        .unwrap();

    let step_outcome = ppu_controller.step(&mut register_bank, 1008).unwrap();
    let display_status = ppu_controller.read_display_status(&register_bank).unwrap();

    assert_eq!(step_outcome.hblank_start_count(), 1);
    assert!(display_status.in_hblank());
    assert!(!display_status.in_vblank());
    assert_eq!(register_bank.vertical_count(), 0);
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::HBlank.bit_mask());
}

#[test]
fn skip_bios_timing_state_starts_midway_through_scanline_0x7e() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank.mark_skipped_bios_boot();
    ppu_controller.initialize_skip_bios_timing_state();

    let pre_hblank_outcome = ppu_controller.step(&mut register_bank, 116).unwrap();

    assert_eq!(pre_hblank_outcome.hblank_start_count(), 0);
    assert_eq!(register_bank.vertical_count(), 0x007E);

    let hblank_outcome = ppu_controller.step(&mut register_bank, 1).unwrap();
    let display_status = ppu_controller.read_display_status(&register_bank).unwrap();

    assert_eq!(hblank_outcome.hblank_start_count(), 1);
    assert!(display_status.in_hblank());
    assert_eq!(register_bank.vertical_count(), 0x007E);
}

#[test]
fn advances_to_the_next_scanline_and_matches_vcounter_on_hdraw_entry() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_status(&mut register_bank, 0x0120)
        .unwrap();
    ppu_controller.step(&mut register_bank, 1008).unwrap();

    let step_outcome = ppu_controller.step(&mut register_bank, 224).unwrap();
    let display_status = ppu_controller.read_display_status(&register_bank).unwrap();

    assert_eq!(register_bank.vertical_count(), 1);
    assert_eq!(step_outcome.vcounter_match_count(), 1);
    assert!(!display_status.in_hblank());
    assert!(display_status.vcounter_matched());
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
}

#[test]
fn enters_and_exits_vblank_at_the_expected_scanlines() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_status(&mut register_bank, 0x0008)
        .unwrap();

    let vblank_entry_outcome = ppu_controller
        .step(&mut register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 160)
        .unwrap();
    let vblank_entry_status = ppu_controller.read_display_status(&register_bank).unwrap();

    assert_eq!(register_bank.vertical_count(), 160);
    assert_eq!(vblank_entry_outcome.vblank_entry_count(), 1);
    assert!(vblank_entry_status.in_vblank());
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VBlank.bit_mask());

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::VBlank.bit_mask())
        .unwrap();

    let vblank_exit_outcome = ppu_controller
        .step(&mut register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 67)
        .unwrap();
    let vblank_exit_status = ppu_controller.read_display_status(&register_bank).unwrap();

    assert_eq!(register_bank.vertical_count(), 227);
    assert_eq!(vblank_exit_outcome.vblank_exit_count(), 1);
    assert!(!vblank_exit_status.in_vblank());
}

#[test]
fn records_frame_start_when_the_scanline_counter_wraps() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let step_outcome = ppu_controller
        .step(&mut register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 228)
        .unwrap();

    assert_eq!(register_bank.vertical_count(), 0);
    assert_eq!(step_outcome.frame_start_count(), 1);
}

#[test]
fn writing_dispstat_preserves_status_bits_and_raises_immediate_vcounter_irq_on_match() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank.set_vertical_count_value(7);
    register_bank.set_display_status_value(0x0003);

    let display_status = ppu_controller
        .write_display_status(&mut register_bank, 0x0720)
        .unwrap();

    assert_eq!(display_status, GbaPpuDisplayStatus::new(0x0727));
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
}

#[test]
fn dispstat_mmio_writes_route_through_the_ppu_controller() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank.set_vertical_count_value(9);
    register_bank.set_display_status_value(0x0002);

    let display_status_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_DISPSTAT_OFFSET, 0x0930)
        .unwrap();

    assert_eq!(display_status_value, 0x0936);
    assert_eq!(register_bank.display_status(), 0x0936);
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
}

#[test]
fn dispcnt_mmio_writes_route_through_the_ppu_controller() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let display_control_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_DISPCNT_OFFSET, 0xD5DD)
        .unwrap();
    let display_control = ppu_controller.read_display_control(&register_bank).unwrap();

    assert_eq!(display_control_value, 0xD5DD);
    assert_eq!(register_bank.display_control_register().raw_value(), 0xD5DD);
    assert_eq!(display_control.display_mode(), 5);
    assert!(display_control.frame_select());
    assert!(display_control.forced_blank());
    assert!(display_control.background_2_enabled());
    assert!(display_control.object_window_enabled());
}

#[test]
fn bg0cnt_mmio_writes_route_through_the_ppu_controller_and_apply_text_background_masks() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let background_control_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BG0CNT_OFFSET, 0xFFFF)
        .unwrap();
    let background_control = ppu_controller
        .read_background_control(&register_bank, GbaBackgroundId::Background0)
        .unwrap();

    assert_eq!(background_control_value, 0xDFFF);
    assert_eq!(
        register_bank
            .background_control_register(GbaBackgroundId::Background0)
            .raw_value(),
        0xDFFF
    );
    assert_eq!(background_control.priority(), 3);
    assert_eq!(background_control.character_base_byte_offset(), 0xC000);
    assert_eq!(background_control.screen_base_byte_offset(), 0xF800);
    assert!(!background_control.wraparound_enabled());
    assert_eq!(background_control.screen_size(), 3);
}

#[test]
fn bg2cnt_mmio_writes_route_through_the_ppu_controller_and_preserve_affine_wraparound_bit() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let background_control_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BG2CNT_OFFSET, 0xFFFF)
        .unwrap();
    let background_control = ppu_controller
        .read_background_control(&register_bank, GbaBackgroundId::Background2)
        .unwrap();

    assert_eq!(background_control_value, 0xFFFF);
    assert_eq!(
        register_bank
            .background_control_register(GbaBackgroundId::Background2)
            .raw_value(),
        0xFFFF
    );
    assert_eq!(background_control.priority(), 3);
    assert!(background_control.uses_256_color_tiles());
    assert!(background_control.wraparound_enabled());
    assert_eq!(background_control.screen_size(), 3);
}

#[test]
fn bg0hofs_mmio_writes_route_through_the_ppu_controller_and_apply_nine_bit_masks() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let background_offset_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BG0HOFS_OFFSET, 0xFFFF)
        .unwrap();
    let background_offset = ppu_controller
        .read_background_offset(&register_bank, GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal)
        .unwrap();

    assert_eq!(background_offset_value, 0x01FF);
    assert_eq!(
        register_bank
            .background_offset_register(GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal)
            .raw_value(),
        0x01FF
    );
    assert_eq!(background_offset.pixel_offset(), 0x01FF);
}

#[test]
fn bg3vofs_mmio_writes_route_through_the_ppu_controller_and_preserve_the_visible_scroll_bits() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let background_offset_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BG3VOFS_OFFSET, 0xABCD)
        .unwrap();
    let background_offset = ppu_controller
        .read_background_offset(&register_bank, GbaBackgroundId::Background3, GbaBackgroundOffsetAxis::Vertical)
        .unwrap();

    assert_eq!(background_offset_value, 0x01CD);
    assert_eq!(
        register_bank
            .background_offset_register(GbaBackgroundId::Background3, GbaBackgroundOffsetAxis::Vertical)
            .raw_value(),
        0x01CD
    );
    assert_eq!(background_offset.pixel_offset(), 0x01CD);
}

#[test]
fn bg2pb_mmio_writes_route_through_the_ppu_controller_and_preserve_signed_affine_coefficients() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let affine_parameter_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BG2PB_OFFSET, 0xFF80)
        .unwrap();
    let affine_parameter = ppu_controller
        .read_affine_background_parameter(&register_bank, GbaAffineBackgroundId::Background2, GbaAffineBackgroundParameterComponent::Pb)
        .unwrap();

    assert_eq!(affine_parameter_value, 0xFF80);
    assert_eq!(
        register_bank
            .affine_background_parameter_register(GbaAffineBackgroundId::Background2, GbaAffineBackgroundParameterComponent::Pb,)
            .raw_value(),
        0xFF80
    );
    assert_eq!(affine_parameter.signed_value(), -128);
}

#[test]
fn bg3x_reference_mmio_writes_route_through_the_ppu_controller_and_sign_extend_the_internal_coordinate() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let reference_lower_halfword = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BG3X_LO_OFFSET, 0x4567)
        .unwrap();
    let reference_upper_halfword = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BG3X_HI_OFFSET, 0x8ABC)
        .unwrap();
    let reference_point = ppu_controller
        .read_affine_background_reference(&register_bank, GbaAffineBackgroundId::Background3, GbaAffineBackgroundReferenceAxis::X)
        .unwrap();

    assert_eq!(reference_lower_halfword, 0x4567);
    assert_eq!(reference_upper_halfword, 0x8ABC);
    assert_eq!(
        register_bank
            .affine_background_reference_register(GbaAffineBackgroundId::Background3, GbaAffineBackgroundReferenceAxis::X)
            .raw_register_value(),
        0x8ABC_4567
    );
    assert_eq!(reference_point.high_halfword(), 0x8ABC);
    assert_eq!(reference_point.low_halfword(), 0x4567);
    assert_eq!(reference_point.sign_extended_value(), 0xFABC_4567u32 as i32);

    let affine_background = ppu_controller
        .prepare_scanline(&register_bank)
        .unwrap()
        .affine_background(GbaAffineBackgroundId::Background3);

    assert_eq!(
        affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::X)
            .raw_register_value(),
        0x8ABC_4567
    );
}

#[test]
fn advances_affine_scanline_state_for_visible_bg2_lines_and_reloads_at_frame_start() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x0403)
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
            GbaAffineBackgroundParameterComponent::Pd,
            0xFFE0,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::X,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
            0x1000,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::Y,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
            0x2000,
        )
        .unwrap();

    ppu_controller
        .step(&mut register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT)
        .unwrap();
    let affine_background = ppu_controller
        .prepare_scanline(&register_bank)
        .unwrap()
        .affine_background(GbaAffineBackgroundId::Background2);

    assert_eq!(register_bank.vertical_count(), 1);
    assert_eq!(
        affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::X)
            .sign_extended_value(),
        0x0000_1010
    );
    assert_eq!(
        affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::Y)
            .sign_extended_value(),
        0x0000_1FE0
    );

    ppu_controller
        .step(&mut register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 227)
        .unwrap();
    let frame_start_affine_background = ppu_controller
        .prepare_scanline(&register_bank)
        .unwrap()
        .affine_background(GbaAffineBackgroundId::Background2);

    assert_eq!(register_bank.vertical_count(), 0);
    assert_eq!(
        frame_start_affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::X)
            .sign_extended_value(),
        0x0000_1000
    );
    assert_eq!(
        frame_start_affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::Y)
            .sign_extended_value(),
        0x0000_2000
    );
}

#[test]
fn bg2x_reference_writes_reload_the_current_affine_scanline_state_mid_frame() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x0403)
        .unwrap();
    ppu_controller
        .write_affine_background_parameter(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundParameterComponent::Pb,
            0x0004,
        )
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::X,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
            0x0010,
        )
        .unwrap();

    ppu_controller
        .step(&mut register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT)
        .unwrap();
    ppu_controller
        .write_affine_background_reference_halfword(
            &mut register_bank,
            GbaAffineBackgroundId::Background2,
            GbaAffineBackgroundReferenceAxis::X,
            emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
            0x00A0,
        )
        .unwrap();

    let affine_background = ppu_controller
        .prepare_scanline(&register_bank)
        .unwrap()
        .affine_background(GbaAffineBackgroundId::Background2);

    assert_eq!(register_bank.vertical_count(), 1);
    assert_eq!(
        ppu_controller
            .read_affine_background_reference(&register_bank, GbaAffineBackgroundId::Background2, GbaAffineBackgroundReferenceAxis::X)
            .unwrap()
            .sign_extended_value(),
        0x0000_00A0
    );
    assert_eq!(
        affine_background
            .current_reference(GbaAffineBackgroundReferenceAxis::X)
            .sign_extended_value(),
        0x0000_00A0
    );
}

#[test]
fn win0h_mmio_writes_route_through_the_ppu_controller_and_expose_typed_window_bounds() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let window_bounds_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_WIN0H_OFFSET, 0xF00A)
        .unwrap();
    let window_bounds = ppu_controller
        .read_window_bounds(&register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal)
        .unwrap();

    assert_eq!(window_bounds_value, 0xF00A);
    assert_eq!(
        register_bank
            .window_bounds_register(GbaWindowId::Window0, GbaWindowAxis::Horizontal)
            .raw_value(),
        0xF00A
    );
    assert_eq!(window_bounds.start_coordinate(), 0xF0);
    assert_eq!(window_bounds.end_coordinate(), 0x0A);
}

#[test]
fn winout_mmio_writes_route_through_the_ppu_controller_and_apply_window_control_visibility_masks() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let window_control_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0xAA55)
        .unwrap();
    let outside_window_control = ppu_controller
        .read_window_control(&register_bank, GbaWindowControlRegion::OutsideWindow)
        .unwrap();
    let object_window_control = ppu_controller
        .read_window_control(&register_bank, GbaWindowControlRegion::ObjectWindow)
        .unwrap();

    assert_eq!(window_control_value, 0x2A15);
    assert_eq!(outside_window_control.raw_value(), 0x15);
    assert!(outside_window_control.background_enabled(GbaBackgroundId::Background0));
    assert!(outside_window_control.background_enabled(GbaBackgroundId::Background2));
    assert!(outside_window_control.objects_enabled());
    assert!(!outside_window_control.color_effects_enabled());
    assert_eq!(object_window_control.raw_value(), 0x2A);
    assert!(object_window_control.background_enabled(GbaBackgroundId::Background1));
    assert!(object_window_control.background_enabled(GbaBackgroundId::Background3));
    assert!(!object_window_control.objects_enabled());
    assert!(object_window_control.color_effects_enabled());
}

#[test]
fn mosaic_mmio_writes_route_through_the_ppu_controller_and_expose_effective_spans() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let mosaic_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_MOSAIC_OFFSET, 0x3210)
        .unwrap();
    let mosaic_control = ppu_controller.read_mosaic_control(&register_bank).unwrap();

    assert_eq!(mosaic_value, 0x3210);
    assert_eq!(mosaic_control.background_horizontal_span(), 1);
    assert_eq!(mosaic_control.background_vertical_span(), 2);
    assert_eq!(mosaic_control.object_horizontal_span(), 3);
    assert_eq!(mosaic_control.object_vertical_span(), 4);
}

#[test]
fn bldcnt_mmio_writes_route_through_the_ppu_controller_and_mask_target_bits() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let blend_control_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BLDCNT_OFFSET, 0xFFFF)
        .unwrap();
    let blend_control = ppu_controller.read_blend_control(&register_bank).unwrap();

    assert_eq!(blend_control_value, 0x3FFF);
    assert_eq!(blend_control.effect(), GbaBlendEffect::Darken);
    assert!(blend_control.target_1_enabled(GbaColorEffectTarget::Object));
    assert!(blend_control.target_2_enabled(GbaColorEffectTarget::Backdrop));
}

#[test]
fn bldalpha_mmio_writes_route_through_the_ppu_controller_and_clamp_effective_coefficients() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let blend_alpha_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BLDALPHA_OFFSET, 0x1F1F)
        .unwrap();
    let blend_alpha = ppu_controller
        .read_blend_alpha_coefficients(&register_bank)
        .unwrap();

    assert_eq!(blend_alpha_value, 0x1F1F);
    assert_eq!(blend_alpha.target_1_coefficient_raw(), 0x1F);
    assert_eq!(blend_alpha.target_2_coefficient_raw(), 0x1F);
    assert_eq!(blend_alpha.target_1_coefficient(), 0x10);
    assert_eq!(blend_alpha.target_2_coefficient(), 0x10);
}

#[test]
fn bldy_mmio_writes_route_through_the_ppu_controller_and_clamp_effective_brightness() {
    let mut ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let brightness_value = ppu_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_BLDY_OFFSET, 0x001F)
        .unwrap();
    let brightness = ppu_controller
        .read_brightness_coefficient(&register_bank)
        .unwrap();

    assert_eq!(brightness_value, 0x001F);
    assert_eq!(brightness.raw_coefficient(), 0x1F);
    assert_eq!(brightness.effective_coefficient(), 0x10);
}
