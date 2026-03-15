use emulation_common_bus::BusDevice;

use crate::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET,
    GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_REGISTER_BG3VOFS_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET,
    GBA_IO_REGISTER_DMA0CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET,
    GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM3CNT_HI_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GbaAffineBackgroundId,
    GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaAffineBackgroundReferenceHalfword, GbaBackgroundId, GbaBackgroundOffsetAxis,
    GbaIoRegisterBank,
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
fn reports_out_of_range_accesses() {
    let register_bank = GbaIoRegisterBank::new();

    let read_error = register_bank.read_u8(0x400).unwrap_err();

    assert_eq!(read_error.message(), "gba io local address 0x00000400 is out of range");
}
