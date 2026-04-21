use emulation_common_bus::BusDevice;

use crate::{
    GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG0HOFS_OFFSET,
    GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PD_OFFSET,
    GBA_IO_REGISTER_BG3VOFS_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET,
    GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_DMA0CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET, GBA_IO_REGISTER_HALTCNT_OFFSET,
    GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET,
    GBA_IO_REGISTER_MOSAIC_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_TM3CNT_HI_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
    GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaAffineBackgroundReferenceHalfword, GbaBackgroundId, GbaBackgroundOffsetAxis, GbaBlendEffect, GbaBrightnessCoefficient,
    GbaColorEffectTarget, GbaIoRegisterBank, GbaWindowAxis, GbaWindowControlRegion, GbaWindowId,
};

#[test]
fn initializes_mgba_reset_visible_register_defaults() {
    let register_bank = GbaIoRegisterBank::new();

    assert_eq!(register_bank.display_control_register().raw_value(), 0x0080);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET))
            .unwrap(),
        0x8000
    );
    assert_eq!(register_bank.key_input(), 0x03FF);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))
            .unwrap(),
        0x0200
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_BG2PA_OFFSET))
            .unwrap(),
        0x0100
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_BG2PD_OFFSET))
            .unwrap(),
        0x0100
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_BG3PA_OFFSET))
            .unwrap(),
        0x0100
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_BG3PD_OFFSET))
            .unwrap(),
        0x0100
    );
}

#[test]
fn marks_skip_bios_postboot_state_without_touching_other_registers() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank.mark_skipped_bios_boot();

    assert_eq!(register_bank.vertical_count(), 0x007E);
    assert_eq!(register_bank.post_boot_flag(), 0x01);
    assert_eq!(register_bank.display_control_register().raw_value(), 0x0080);
}

#[test]
fn resetting_to_power_on_defaults_clears_runtime_io_state() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x1234)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET), 0x0930)
        .unwrap();
    register_bank.mark_skipped_bios_boot();

    register_bank.reset_to_power_on_defaults();

    assert_eq!(register_bank.display_control_register().raw_value(), 0x0080);
    assert_eq!(register_bank.display_status(), 0x0000);
    assert_eq!(register_bank.interrupt_enable(), 0x0000);
    assert_eq!(register_bank.vertical_count(), 0x0000);
    assert_eq!(register_bank.post_boot_flag(), 0x00);
}

#[test]
fn applies_masks_to_keypad_interrupt_waitstate_and_ime_registers() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0xFFFF)
        .unwrap();

    assert_eq!(register_bank.key_control(), 0xC3FF);
    assert_eq!(register_bank.interrupt_enable(), 0x3FFF);
    assert_eq!(register_bank.waitstate_control(), 0x5FFF);
    assert_eq!(register_bank.master_interrupt_enable(), 0x0001);
}

#[test]
fn masks_serial_control_and_mode_control_register_bits() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET), 0xFFFF)
        .unwrap();

    assert_eq!(register_bank.serial_control(), 0x7FFF);
    assert_eq!(register_bank.mode_control(), 0xC1FF);
}

#[test]
fn masks_audio_register_bits_using_mgba_visible_values() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET), 0xFFFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET))
            .unwrap(),
        0x007F
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET))
            .unwrap(),
        0xFFC0
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET))
            .unwrap(),
        0x4000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET))
            .unwrap(),
        0x40FF
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))
            .unwrap(),
        0x770F
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))
            .unwrap(),
        0x0080
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))
            .unwrap(),
        0xC3FE
    );
}

#[test]
fn sound_enable_status_helper_preserves_master_enable_bit() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0080)
        .unwrap();
    register_bank.set_sound_enable_status_mask(0x0A);

    assert_eq!(register_bank.sound_enable_status_mask(), 0x0A);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))
            .unwrap(),
        0x008A
    );

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0000)
        .unwrap();
    register_bank.set_sound_enable_status_mask(0x04);

    assert_eq!(register_bank.sound_enable_status_mask(), 0x04);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))
            .unwrap(),
        0x0004
    );
}

#[test]
fn masks_background_control_register_bits_by_background() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_BG0CNT_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_BG2CNT_OFFSET), 0xFFFF)
        .unwrap();

    assert_eq!(
        register_bank
            .background_control_register(GbaBackgroundId::Background0)
            .raw_value(),
        0xDFFF
    );
    assert_eq!(
        register_bank
            .background_control_register(GbaBackgroundId::Background2)
            .raw_value(),
        0xFFFF
    );
    assert!(
        !register_bank
            .background_control_register(GbaBackgroundId::Background0)
            .wraparound_enabled()
    );
    assert!(
        register_bank
            .background_control_register(GbaBackgroundId::Background2)
            .wraparound_enabled()
    );
}

#[test]
fn masks_background_offset_registers_to_the_visible_nine_bits() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_BG0HOFS_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_BG3VOFS_OFFSET), 0xABCD)
        .unwrap();

    assert_eq!(
        register_bank
            .background_offset_register(GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal)
            .raw_value(),
        0x01FF
    );
    assert_eq!(
        register_bank
            .background_offset_register(GbaBackgroundId::Background3, GbaBackgroundOffsetAxis::Vertical)
            .raw_value(),
        0x01CD
    );
    assert_eq!(
        register_bank
            .background_offset_register(GbaBackgroundId::Background3, GbaBackgroundOffsetAxis::Vertical)
            .pixel_offset(),
        0x01CD
    );
}

#[test]
fn preserves_affine_background_parameter_and_reference_point_register_bits() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(
            u32::from(GbaAffineBackgroundId::Background2.parameter_register_offset(GbaAffineBackgroundParameterComponent::Pb)),
            0xFF80,
        )
        .unwrap();
    register_bank
        .write_halfword(
            u32::from(
                GbaAffineBackgroundId::Background3.reference_register_offset(GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::Low),
            ),
            0x4567,
        )
        .unwrap();
    register_bank
        .write_halfword(
            u32::from(
                GbaAffineBackgroundId::Background3.reference_register_offset(GbaAffineBackgroundReferenceAxis::X, GbaAffineBackgroundReferenceHalfword::High),
            ),
            0x8ABC,
        )
        .unwrap();

    let affine_parameter = register_bank.affine_background_parameter_register(GbaAffineBackgroundId::Background2, GbaAffineBackgroundParameterComponent::Pb);
    let reference_point = register_bank.affine_background_reference_register(GbaAffineBackgroundId::Background3, GbaAffineBackgroundReferenceAxis::X);

    assert_eq!(affine_parameter.raw_value(), 0xFF80);
    assert_eq!(affine_parameter.signed_value(), -128);
    assert_eq!(reference_point.raw_register_value(), 0x8ABC_4567);
    assert_eq!(reference_point.high_halfword(), 0x8ABC);
    assert_eq!(reference_point.low_halfword(), 0x4567);
    assert_eq!(reference_point.sign_extended_value(), 0xFABC_4567u32 as i32);
}

#[test]
fn preserves_window_register_bits_and_masks_window_control_bytes() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WIN1H_OFFSET), 0xAB34)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WINOUT_OFFSET), 0xAA55)
        .unwrap();

    let window_bounds = register_bank.window_bounds_register(GbaWindowId::Window1, GbaWindowAxis::Horizontal);
    let outside_window_control = register_bank.window_control_register(GbaWindowControlRegion::OutsideWindow);
    let object_window_control = register_bank.window_control_register(GbaWindowControlRegion::ObjectWindow);

    assert_eq!(window_bounds.raw_value(), 0xAB34);
    assert_eq!(window_bounds.start_coordinate(), 0xAB);
    assert_eq!(window_bounds.end_coordinate(), 0x34);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_WINOUT_OFFSET))
            .unwrap(),
        0x2A15
    );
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
fn preserves_mosaic_and_color_effect_register_bits_with_effective_coefficients() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_MOSAIC_OFFSET), 0x3210)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_BLDCNT_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_BLDALPHA_OFFSET), 0x1F1F)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_BLDY_OFFSET), 0x001F)
        .unwrap();

    let mosaic_control = register_bank.mosaic_control_register();
    let blend_control = register_bank.blend_control_register();
    let blend_alpha = register_bank.blend_alpha_coefficients_register();
    let brightness = register_bank.brightness_coefficient_register();

    assert_eq!(mosaic_control.raw_value(), 0x3210);
    assert_eq!(mosaic_control.object_horizontal_span(), 3);
    assert_eq!(mosaic_control.object_vertical_span(), 4);
    assert_eq!(blend_control.raw_value(), 0x3FFF);
    assert_eq!(blend_control.effect(), GbaBlendEffect::Darken);
    assert!(blend_control.target_1_enabled(GbaColorEffectTarget::Object));
    assert!(blend_control.target_2_enabled(GbaColorEffectTarget::Backdrop));
    assert_eq!(blend_alpha.raw_value(), 0x1F1F);
    assert_eq!(blend_alpha.target_1_coefficient_raw(), 0x1F);
    assert_eq!(blend_alpha.target_2_coefficient(), 0x10);
    assert_eq!(brightness, GbaBrightnessCoefficient::new(0x001F));
    assert_eq!(brightness.raw_coefficient(), 0x1F);
    assert_eq!(brightness.effective_coefficient(), 0x10);
}

#[test]
fn masks_timer_control_register_bits() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_TM3CNT_HI_OFFSET), 0xFFFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET))
            .unwrap(),
        0x00C7
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM3CNT_HI_OFFSET))
            .unwrap(),
        0x00C7
    );
}

#[test]
fn visible_readback_halfword_write_updates_timer_counter_storage_directly() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_TM0CNT_LO_OFFSET, 0xBEEF);

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
            .unwrap(),
        0xBEEF
    );
}

#[test]
fn interrupt_control_generation_advances_when_ie_if_and_ime_change() {
    let mut register_bank = GbaIoRegisterBank::new();
    let initial_generation = register_bank.interrupt_control_state_generation();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x0001)
        .unwrap();
    let generation_after_ie_write = register_bank.interrupt_control_state_generation();
    register_bank.request_interrupts(0x0001);
    let generation_after_if_write = register_bank.interrupt_control_state_generation();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0x0001)
        .unwrap();

    assert!(generation_after_ie_write > initial_generation);
    assert!(generation_after_if_write > generation_after_ie_write);
    assert!(register_bank.interrupt_control_state_generation() > generation_after_if_write);
}

#[test]
fn resetting_to_power_on_defaults_resets_interrupt_control_generation() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x0001)
        .unwrap();
    assert!(register_bank.interrupt_control_state_generation() > 0);

    register_bank.reset_to_power_on_defaults();

    assert_eq!(register_bank.interrupt_control_state_generation(), 0);
}

#[test]
fn masks_dma_control_register_bits_by_channel() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_DMA0CNT_HI_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_DMA3CNT_HI_OFFSET), 0xFFFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_DMA0CNT_HI_OFFSET))
            .unwrap(),
        0xF7E0
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_DMA3CNT_HI_OFFSET))
            .unwrap(),
        0xFFE0
    );
}

#[test]
fn clears_requested_interrupt_bits_when_if_is_written() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank.request_interrupts(0x03FF);

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), 0x03FF)
        .unwrap();

    assert_eq!(register_bank.interrupt_request(), 0x0000);
}

#[test]
fn ignores_cpu_writes_to_read_only_keyinput_and_vcount_bytes() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank.set_key_input_register_value(0x0123);
    register_bank.set_vertical_count_value(0x0055);

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET), 0x0000)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET), 0x00AA)
        .unwrap();

    assert_eq!(register_bank.key_input(), 0x0123);
    assert_eq!(register_bank.vertical_count(), 0x0055);
}

#[test]
fn preserves_dispstat_status_bits_while_accepting_irq_and_vcount_writes() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank.set_display_status_value(0x0007);

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET), 0xFFFF)
        .unwrap();

    assert_eq!(register_bank.display_status(), 0xFF3F);
}

#[test]
fn exposes_the_post_boot_flag_as_a_single_byte_register() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_u8(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 0xFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_u8(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
            .unwrap(),
        0x01
    );
}

#[test]
fn clears_the_stop_request_bit_from_visible_system_control_storage() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 0x8001)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
            .unwrap(),
        0x0001
    );

    register_bank
        .write_u8(u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET), 0xFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
            .unwrap(),
        0x7F01
    );
}

#[test]
fn treats_hidden_io_offsets_as_inert_zero_filled_space() {
    let register_bank = GbaIoRegisterBank::new();

    assert_eq!(register_bank.read_u8(0x400).unwrap(), 0x00);
    assert_eq!(register_bank.read_halfword(0x410).unwrap(), 0x0000);
}

#[test]
fn ignores_writes_to_hidden_io_offsets_without_touching_visible_storage() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank.write_u8(0x410, 0xAA).unwrap();
    register_bank.write_halfword(0x410, 0xBEEF).unwrap();

    assert_eq!(register_bank.read_u8(0x410).unwrap(), 0x00);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET))
            .unwrap(),
        0x0000
    );
}

#[test]
fn mirrors_hidden_exwaitcnt_offsets_into_internal_storage() {
    let mut register_bank = GbaIoRegisterBank::new();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET))
            .unwrap(),
        0x0020
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))
            .unwrap(),
        0x0D00
    );
    assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 2);
    assert_eq!(register_bank.ewram_word_waitstate_cycles(), 5);

    register_bank
        .write_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0xABCD)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET))
            .unwrap(),
        0x0020
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))
            .unwrap(),
        0x0C00
    );
    assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 3);
    assert_eq!(register_bank.ewram_word_waitstate_cycles(), 7);
}

#[test]
fn waitstate_timing_generation_changes_only_when_waitstate_state_changes() {
    let mut register_bank = GbaIoRegisterBank::new();

    assert_eq!(register_bank.waitstate_timing_generation(), 0);

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014)
        .unwrap();
    let generation_after_waitcnt_write = register_bank.waitstate_timing_generation();
    assert!(generation_after_waitcnt_write > 0);

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014)
        .unwrap();
    assert_eq!(register_bank.waitstate_timing_generation(), generation_after_waitcnt_write);

    register_bank
        .write_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00)
        .unwrap();
    let generation_after_exwait_write = register_bank.waitstate_timing_generation();
    assert!(generation_after_exwait_write > generation_after_waitcnt_write);

    register_bank
        .write_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00)
        .unwrap();
    assert_eq!(register_bank.waitstate_timing_generation(), generation_after_exwait_write);
}

#[test]
fn preserves_effective_ewram_timing_when_hidden_exwaitcnt_hi_requests_zero_waitstates() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0F00)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))
            .unwrap(),
        0x0F00
    );
    assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 3);
    assert_eq!(register_bank.ewram_word_waitstate_cycles(), 7);
}

#[test]
fn ignores_hidden_exwaitcnt_byte_writes_while_preserving_hidden_halfword_updates() {
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_u8(u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0xAA)
        .unwrap();
    register_bank
        .write_u8(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0xBB)
        .unwrap();
    register_bank
        .write_u8(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET + 1), 0x0C)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET))
            .unwrap(),
        0x0020
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))
            .unwrap(),
        0x0D00
    );
    assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 2);
    assert_eq!(register_bank.ewram_word_waitstate_cycles(), 5);

    register_bank
        .write_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))
            .unwrap(),
        0x0C00
    );
    assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 3);
    assert_eq!(register_bank.ewram_word_waitstate_cycles(), 7);
}

#[test]
fn reports_out_of_range_accesses_past_the_16_bit_io_window() {
    let register_bank = GbaIoRegisterBank::new();

    let read_error = register_bank.read_u8(0x1_0000).unwrap_err();

    assert_eq!(read_error.message(), "gba io local address 0x00010000 is out of range");
}
