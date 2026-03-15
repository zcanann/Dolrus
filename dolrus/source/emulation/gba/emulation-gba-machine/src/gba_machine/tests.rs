use common_types::FrameIndex;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_input::{GBA_KEY_MASK, GbaKey};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG2VOFS_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET,
    GBA_IO_REGISTER_BG3X_LO_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET,
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET,
    GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET,
    GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET,
    GBA_IO_REGISTER_SIOMLT_SEND_OFFSET, GBA_IO_REGISTER_SIOMULTI0_OFFSET, GBA_IO_REGISTER_SIOMULTI1_OFFSET, GBA_IO_REGISTER_SIOMULTI2_OFFSET,
    GBA_IO_REGISTER_SIOMULTI3_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId,
    GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaBackgroundId, GbaBackgroundOffsetAxis, GbaBlendEffect, GbaColorEffectTarget,
    GbaWindowAxis, GbaWindowControlRegion, GbaWindowId,
};
use emulation_gba_ppu::{GbaPpuColor, GbaPpuScanlineOutput};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode, GbaSerialTransferCompletion, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};
use emulation_gba_timers::GbaTimerId;

use super::{GbaMachine, dma_audio_binding::refresh_audio_dma_binding_for_channel};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_PPU_HDRAW_CYCLE_COUNT: u32 = 1008;
const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn hblank_ppu_edges_activate_hblank_dma_channels() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0000, 0x5A5A);
    configure_dma_channel(&mut machine, GbaDmaChannelId::Dma1, 0xA000);

    let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, 0x0300_0000), 0x5A5A);
    assert_no_pending_dma(&machine);
}

#[test]
fn machine_key_presses_update_the_active_low_keyinput_register() {
    let mut machine = GbaMachine::new().unwrap();

    assert!(!machine.press_key(GbaKey::A).unwrap());
    assert!(!machine.press_key(GbaKey::Start).unwrap());

    assert_eq!(
        machine.input_controller.key_input_register_value(),
        GBA_KEY_MASK ^ (GbaKey::A.bit_mask() | GbaKey::Start.bit_mask())
    );
    assert_eq!(machine.input_controller.pressed_keys_mask(), GbaKey::A.bit_mask() | GbaKey::Start.bit_mask());
    assert!(machine.input_controller.is_key_pressed(GbaKey::A));
    assert!(!machine.input_controller.is_key_pressed(GbaKey::B));

    assert!(!machine.release_key(GbaKey::A).unwrap());
    assert_eq!(machine.input_controller.key_input_register_value(), GBA_KEY_MASK ^ GbaKey::Start.bit_mask());
}

#[test]
fn machine_key_control_writes_reevaluate_existing_pressed_keys_for_keypad_irqs() {
    let mut machine = GbaMachine::new().unwrap();

    assert!(!machine.press_key(GbaKey::A).unwrap());
    assert_eq!(
        machine
            .write_key_control(0x4000 | GbaKey::A.bit_mask())
            .unwrap(),
        0x4001
    );

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn machine_press_key_requests_keypad_irqs_when_selected_keys_match() {
    let mut machine = GbaMachine::new().unwrap();

    assert_eq!(
        machine
            .write_key_control(0x4000 | GbaKey::A.bit_mask() | GbaKey::B.bit_mask())
            .unwrap(),
        0x4003
    );
    assert!(!machine.press_key(GbaKey::L).unwrap());
    assert!(machine.press_key(GbaKey::B).unwrap());

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_routes_key_control_byte_writes_through_input_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();

    assert!(!machine.press_key(GbaKey::A).unwrap());

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                u32::from(GbaKey::A.bit_mask()),
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x7C,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_KEYCNT_OFFSET), 0x4001);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_routes_dispstat_byte_writes_through_ppu_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.set_vertical_count_value(3);
            register_bank.set_display_status_value(0x0002);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x30,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x03,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_DISPSTAT_OFFSET), 0x0336);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_exposes_typed_dispcnt_bits_after_split_byte_writes() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xDD,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xD5,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_DISPCNT_OFFSET), 0xD5DD);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let display_control = register_bank.display_control_register();

            assert_eq!(display_control.display_mode(), 5);
            assert!(display_control.frame_select());
            assert!(display_control.forced_blank());
            assert!(display_control.background_2_enabled());
            assert!(display_control.object_window_enabled());
            Ok(())
        })
        .unwrap();
}

#[test]
fn machine_exposes_unified_ppu_scanline_output_for_the_active_display_mode() {
    let mut machine = GbaMachine::new().unwrap();
    machine.memory_map.write_palette_entry(0, 0x4A52).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0005)?;
            Ok(())
        })
        .unwrap();

    let scanline_output = machine.resolve_scanline_output().unwrap();

    assert!(matches!(scanline_output, GbaPpuScanlineOutput::Mode5(_)));
    assert_eq!(scanline_output.display_mode(), 5);
    assert_eq!(scanline_output.scanline(), 0);
    assert_eq!(scanline_output.color(0), Some(GbaPpuColor::new(0x4A52)));
}

#[test]
fn machine_visible_frame_captures_each_completed_scanline_within_one_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine.memory_map.write_video_ram_halfword(0, 0x001F).unwrap();
    machine
        .memory_map
        .write_video_ram_halfword(240u32 * 2, 0x03E0)
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0403)?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pd,
                0x0100,
            )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::X,
                    emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::Y,
                    emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 2).unwrap();
    let visible_frame = machine.visible_frame();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 2);
    assert_eq!(visible_frame.captured_scanline_count(), 2);
    assert!(visible_frame.scanline_captured(0));
    assert!(visible_frame.scanline_captured(1));
    assert!(!visible_frame.scanline_captured(2));
    assert_eq!(visible_frame.color(0, 0), Some(GbaPpuColor::new(0x001F)));
    assert_eq!(visible_frame.color(1, 0), Some(GbaPpuColor::new(0x03E0)));
    assert_eq!(visible_frame.color(2, 0), None);
}

#[test]
fn machine_visible_frame_is_cleared_when_the_ppu_starts_a_new_frame() {
    let mut machine = GbaMachine::new().unwrap();
    machine.memory_map.write_palette_entry(0, 0x4210).unwrap();

    let first_hblank_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(first_hblank_outcome.ppu_step_outcome().hblank_start_count(), 1);
    assert_eq!(machine.visible_frame().captured_scanline_count(), 1);
    assert_eq!(machine.visible_frame().color(0, 0), Some(GbaPpuColor::new(0x4210)));

    let frame_restart_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 228) - GBA_PPU_HDRAW_CYCLE_COUNT)
        .unwrap();

    assert_eq!(frame_restart_outcome.ppu_step_outcome().frame_start_count(), 1);
    assert_eq!(machine.visible_frame().captured_scanline_count(), 0);
    assert!(!machine.visible_frame().scanline_captured(0));
    assert_eq!(machine.visible_frame().color(0, 0), None);
}

#[test]
fn machine_completed_frame_is_latched_at_vblank_entry() {
    let mut machine = GbaMachine::new().unwrap();
    configure_mode_3_identity_background(&mut machine);
    machine.memory_map.write_video_ram_halfword(0, 0x001F).unwrap();
    machine
        .memory_map
        .write_video_ram_halfword(159u32 * 240 * 2, 0x03E0)
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    let completed_frame = machine.completed_frame().unwrap();
    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.completed_frame_handoff_count(), 1);
    assert_eq!(step_outcome.latest_completed_frame_index(), Some(FrameIndex(0)));
    assert_eq!(completed_frame.frame_index(), FrameIndex(0));
    assert_eq!(completed_frame.visible_frame().captured_scanline_count(), 160);
    assert_eq!(completed_frame.visible_frame().color(0, 0), Some(GbaPpuColor::new(0x001F)));
    assert_eq!(completed_frame.visible_frame().color(159, 0), Some(GbaPpuColor::new(0x03E0)));
}

#[test]
fn machine_completed_frame_persists_until_the_next_vblank_handoff() {
    let mut machine = GbaMachine::new().unwrap();
    configure_mode_3_identity_background(&mut machine);
    machine.memory_map.write_video_ram_halfword(0, 0x001F).unwrap();

    let first_frame_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(first_frame_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(first_frame_outcome.completed_frame_handoff_count(), 1);
    assert_eq!(first_frame_outcome.latest_completed_frame_index(), Some(FrameIndex(0)));
    assert_eq!(machine.completed_frame().unwrap().visible_frame().color(0, 0), Some(GbaPpuColor::new(0x001F)));

    machine.memory_map.write_video_ram_halfword(0, 0x03E0).unwrap();

    let next_frame_start_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 68) + GBA_PPU_HDRAW_CYCLE_COUNT)
        .unwrap();

    assert_eq!(next_frame_start_outcome.ppu_step_outcome().frame_start_count(), 1);
    assert_eq!(next_frame_start_outcome.completed_frame_handoff_count(), 0);
    assert_eq!(next_frame_start_outcome.latest_completed_frame_index(), None);
    assert_eq!(machine.visible_frame().captured_scanline_count(), 1);
    assert_eq!(machine.visible_frame().color(0, 0), Some(GbaPpuColor::new(0x03E0)));
    assert_eq!(machine.completed_frame().unwrap().frame_index(), FrameIndex(0));
    assert_eq!(machine.completed_frame().unwrap().visible_frame().color(0, 0), Some(GbaPpuColor::new(0x001F)));

    let second_frame_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - GBA_PPU_HDRAW_CYCLE_COUNT)
        .unwrap();

    assert_eq!(second_frame_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(second_frame_outcome.completed_frame_handoff_count(), 1);
    assert_eq!(second_frame_outcome.latest_completed_frame_index(), Some(FrameIndex(1)));
    assert_eq!(machine.completed_frame().unwrap().frame_index(), FrameIndex(1));
    assert_eq!(machine.completed_frame().unwrap().visible_frame().color(0, 0), Some(GbaPpuColor::new(0x03E0)));
}

#[test]
fn machine_step_outcome_counts_multiple_completed_frame_handoffs_within_one_step() {
    let mut machine = GbaMachine::new().unwrap();
    configure_mode_3_identity_background(&mut machine);
    machine.memory_map.write_video_ram_halfword(0, 0x001F).unwrap();

    let step_outcome = machine
        .step(GBA_PPU_SCANLINE_CYCLE_COUNT * (160 + 68 + 160))
        .unwrap();

    assert_eq!(step_outcome.completed_frame_handoff_count(), 2);
    assert_eq!(step_outcome.latest_completed_frame_index(), Some(FrameIndex(1)));
    assert_eq!(machine.completed_frame().unwrap().frame_index(), FrameIndex(1));
}

#[test]
fn cpu_memory_view_exposes_typed_bg0cnt_fields_after_split_byte_writes() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG0CNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG0CNT_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BG0CNT_OFFSET), 0xDFFF);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let background_control = register_bank.background_control_register(GbaBackgroundId::Background0);

            assert_eq!(background_control.priority(), 3);
            assert_eq!(background_control.character_base_byte_offset(), 0xC000);
            assert_eq!(background_control.screen_base_byte_offset(), 0xF800);
            assert!(!background_control.wraparound_enabled());
            assert_eq!(background_control.screen_size(), 3);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_exposes_typed_bg2vofs_fields_after_split_byte_writes() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG2VOFS_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xCD,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG2VOFS_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xAB,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BG2VOFS_OFFSET), 0x01CD);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let background_offset = register_bank.background_offset_register(GbaBackgroundId::Background2, GbaBackgroundOffsetAxis::Vertical);

            assert_eq!(background_offset.raw_value(), 0x01CD);
            assert_eq!(background_offset.pixel_offset(), 0x01CD);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_exposes_typed_bg2pb_fields_after_split_byte_writes() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG2PB_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x80,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG2PB_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BG2PB_OFFSET), 0xFF80);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let affine_parameter =
                register_bank.affine_background_parameter_register(GbaAffineBackgroundId::Background2, GbaAffineBackgroundParameterComponent::Pb);

            assert_eq!(affine_parameter.raw_value(), 0xFF80);
            assert_eq!(affine_parameter.signed_value(), -128);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_exposes_typed_bg3x_fields_after_split_byte_writes() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG3X_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x67,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG3X_LO_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x45,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG3X_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xBC,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG3X_HI_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x8A,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BG3X_LO_OFFSET), 0x4567);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BG3X_HI_OFFSET), 0x8ABC);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let reference_point = register_bank.affine_background_reference_register(GbaAffineBackgroundId::Background3, GbaAffineBackgroundReferenceAxis::X);

            assert_eq!(reference_point.raw_register_value(), 0x8ABC_4567);
            assert_eq!(reference_point.high_halfword(), 0x8ABC);
            assert_eq!(reference_point.low_halfword(), 0x4567);
            assert_eq!(reference_point.sign_extended_value(), 0xFABC_4567u32 as i32);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_exposes_typed_window_fields_after_split_byte_writes() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WIN1H_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x34,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WIN1H_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xAB,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WINOUT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x55,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WINOUT_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xAA,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WIN1H_OFFSET), 0xAB34);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WINOUT_OFFSET), 0x2A15);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let window_bounds = register_bank.window_bounds_register(GbaWindowId::Window1, GbaWindowAxis::Horizontal);
            let outside_window_control = register_bank.window_control_register(GbaWindowControlRegion::OutsideWindow);
            let object_window_control = register_bank.window_control_register(GbaWindowControlRegion::ObjectWindow);

            assert_eq!(window_bounds.start_coordinate(), 0xAB);
            assert_eq!(window_bounds.end_coordinate(), 0x34);
            assert_eq!(outside_window_control.raw_value(), 0x15);
            assert!(outside_window_control.background_enabled(GbaBackgroundId::Background0));
            assert!(outside_window_control.background_enabled(GbaBackgroundId::Background2));
            assert!(outside_window_control.objects_enabled());
            assert_eq!(object_window_control.raw_value(), 0x2A);
            assert!(object_window_control.background_enabled(GbaBackgroundId::Background1));
            assert!(object_window_control.background_enabled(GbaBackgroundId::Background3));
            assert!(object_window_control.color_effects_enabled());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_exposes_typed_color_effect_fields_after_split_byte_writes() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BLDCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BLDCNT_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BLDALPHA_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x1F,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BLDALPHA_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x1F,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BLDY_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x1F,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BLDY_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xAA,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BLDCNT_OFFSET), 0x3FFF);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BLDALPHA_OFFSET), 0x1F1F);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BLDY_OFFSET), 0x001F);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let blend_control = register_bank.blend_control_register();
            let blend_alpha = register_bank.blend_alpha_coefficients_register();
            let brightness = register_bank.brightness_coefficient_register();

            assert_eq!(blend_control.effect(), GbaBlendEffect::Darken);
            assert!(blend_control.target_1_enabled(GbaColorEffectTarget::Object));
            assert!(blend_control.target_2_enabled(GbaColorEffectTarget::Backdrop));
            assert_eq!(blend_alpha.target_1_coefficient_raw(), 0x1F);
            assert_eq!(blend_alpha.target_2_coefficient(), 0x10);
            assert_eq!(brightness.raw_coefficient(), 0x1F);
            assert_eq!(brightness.effective_coefficient(), 0x10);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_routes_audio_control_byte_writes_through_audio_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x00,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x08,
            )
        })
        .unwrap();

    let step_outcome = machine.step(1).unwrap();
    let channel_a_summary = step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x0000);
    assert_eq!(channel_a_summary.sample_count(), 1);
    assert_eq!(channel_a_summary.last_output_sample(), 0);
}

#[test]
fn cpu_memory_view_routes_audio_fifo_word_writes_through_audio_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_FIFO_A_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x1122_3344,
            )
        })
        .unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();

    let step_outcome = machine.step(1).unwrap();
    let channel_a_summary = step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0080);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_FIFO_A_LO_OFFSET), 0x0000);
    assert_eq!(channel_a_summary.sample_count(), 1);
    assert_eq!(channel_a_summary.last_output_sample(), 0x44);
}

#[test]
fn machine_serial_payload_writes_are_reported_through_serial_port_state() {
    let mut machine = GbaMachine::new().unwrap();

    assert_eq!(machine.write_serial_multiplayer_send_data(0xCAFE).unwrap(), 0xCAFE);
    let multiplayer_send_state = machine.serial_port_state().unwrap();

    assert_eq!(multiplayer_send_state.mode(), GbaSerialMode::Gpio);
    assert!(!multiplayer_send_state.transfer_in_progress());
    assert_eq!(multiplayer_send_state.remaining_transfer_cycle_count(), None);
    assert_eq!(multiplayer_send_state.transfer_cycle_count(), None);
    assert_eq!(multiplayer_send_state.multiplayer_send_data(), 0xCAFE);
    assert_eq!(multiplayer_send_state.normal_8_data(), 0xFE);

    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    let normal_8_state = machine.serial_port_state().unwrap();

    assert_eq!(normal_8_state.multiplayer_send_data(), 0x007A);
    assert_eq!(normal_8_state.normal_8_data(), 0x7A);

    assert_eq!(machine.write_serial_normal_32_data(0x1122_3344).unwrap(), 0x1122_3344);
    let normal_32_state = machine.serial_port_state().unwrap();

    assert_eq!(normal_32_state.normal_32_data(), 0x1122_3344);
}

#[test]
fn machine_serial_control_writes_update_mode_and_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.set_serial_multiplayer_device_id(2).unwrap(), 2);
    machine.set_serial_connected_device_count(2).unwrap();
    assert_eq!(machine.write_serial_multiplayer_send_data(0xCAFE).unwrap(), 0xCAFE);
    assert_eq!(machine.write_serial_control(0x2000).unwrap(), 0x202C);
    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Multiplayer);
    assert_eq!(serial_port_state.multiplayer_device_id(), 2);
    assert_eq!(serial_port_state.connected_device_count(), 2);
    assert_eq!(serial_port_state.multiplayer_send_data(), 0xCAFE);
    assert!(!serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), None);
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(94_884));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.serial_control(), 0x202C);
            assert_eq!(register_bank.mode_control(), 0x0005);
            Ok(())
        })
        .unwrap();
}

#[test]
fn machine_gpio_activity_is_reported_through_serial_port_state() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x81FF).unwrap();

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Gpio);
    assert!(serial_port_state.gpio_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Gpio));
}

#[test]
fn machine_uart_payload_writes_are_reported_through_serial_port_state() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_control(0x3000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Uart);
    assert_eq!(serial_port_state.normal_8_data(), 0x7A);
    assert!(serial_port_state.uart_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Uart));
}

#[test]
fn machine_joybus_writes_are_reported_through_serial_port_state() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0xC000).unwrap();
    assert_eq!(machine.write_serial_joybus_control(0x0040).unwrap(), 0x0040);
    assert_eq!(machine.write_serial_joybus_status(0x0030).unwrap(), 0x0030);
    assert_eq!(machine.write_serial_joybus_transmit_data(0x1122_3344).unwrap(), 0x1122_3344);

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_control(), 0x0040);
    assert_eq!(serial_port_state.joybus_status(), 0x0038);
    assert_eq!(serial_port_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(serial_port_state.joybus_receive_data(), 0);
    assert_eq!(machine.pending_serial_joybus_host_command().unwrap(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(serial_port_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(serial_port_state.joybus_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::JoyBus));
}

#[test]
fn machine_executes_joybus_commands_through_the_serial_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0xC000).unwrap();
    machine.write_serial_joybus_control(0x0040).unwrap();

    let command_outcome = machine
        .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
        .unwrap();
    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(command_outcome.response_len(), 1);
    assert_eq!(command_outcome.response_bytes(), &[0x02]);
    assert!(command_outcome.interrupt_requested());
    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_control(), 0x0042);
    assert_eq!(serial_port_state.joybus_status(), 0x0002);
    assert_eq!(serial_port_state.joybus_receive_data(), 0x1122_3344);
    assert_eq!(machine.pending_serial_joybus_host_command().unwrap(), None);
    assert_eq!(serial_port_state.pending_joybus_host_command(), None);
    assert!(!serial_port_state.joybus_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), None);
}

#[test]
fn cpu_reads_of_joybus_receive_data_clear_the_receive_status_bit() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0xC000).unwrap();
    machine
        .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
        .unwrap();

    let loaded_value = machine
        .memory_map
        .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(loaded_value, 0x1122_3344);
    assert_eq!(serial_port_state.joybus_control(), 0x0002);
    assert_eq!(serial_port_state.joybus_status(), 0x0000);
    assert_eq!(serial_port_state.joybus_receive_data(), 0x1122_3344);
}

#[test]
fn cpu_writes_of_joybus_transmit_data_surface_pending_host_commands() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0xC000).unwrap();
    machine.write_serial_joybus_status(0x0030).unwrap();
    machine
        .memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET),
            Arm7tdmiMemoryAccessWidth::Word,
            0x1122_3344,
        )
        .unwrap();

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_status(), 0x0038);
    assert_eq!(serial_port_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(machine.pending_serial_joybus_host_command().unwrap(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(serial_port_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(serial_port_state.joybus_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::JoyBus));
}

#[test]
fn cpu_memory_view_routes_joybus_mode_and_payload_writes_through_serial_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_RCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xC000,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0047,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x003A,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x1122_3344,
            )
        })
        .unwrap();

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_control(), 0x0040);
    assert_eq!(serial_port_state.joybus_status(), 0x0038);
    assert_eq!(serial_port_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(machine.pending_serial_joybus_host_command().unwrap(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(serial_port_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
}

#[test]
fn cpu_memory_view_routes_multiplayer_control_and_payload_writes_through_serial_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();
    machine.set_serial_connected_device_count(2).unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_RCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0000,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x2000,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xCAFE,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x2082,
            )
        })
        .unwrap();

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Multiplayer);
    assert_eq!(serial_port_state.multiplayer_send_data(), 0xCAFE);
    assert!(serial_port_state.transfer_in_progress());
    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 0,
            send_data: 0xCAFE,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
}

#[test]
fn cpu_memory_view_routes_timer_reload_and_control_writes_through_timer_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x00C0_FFFE,
            )
        })
        .unwrap();

    assert_eq!(machine.timer_controller.reload_value(GbaTimerId::Timer0), 0xFFFE);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_TM0CNT_LO_OFFSET), 0xFFFE);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_TM0CNT_HI_OFFSET), 0x00C0);

    let first_step_outcome = machine.step(1).unwrap();
    let second_step_outcome = machine.step(1).unwrap();

    assert_eq!(
        first_step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        0
    );
    assert_eq!(
        second_step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        1
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_TM0CNT_LO_OFFSET), 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_memory_view_routes_dma_register_writes_through_dma_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma0;
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();
    write_halfword(&mut machine, 0x0200_0200, 0x1122);
    write_halfword(&mut machine, 0x0200_0202, 0x3344);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(source_lower_register_offset),
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_0200,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
                Arm7tdmiMemoryAccessWidth::Word,
                0x0300_0200,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset()),
                Arm7tdmiMemoryAccessWidth::Word,
                0x8000_0002,
            )
        })
        .unwrap();

    assert_eq!(machine.dma_controller.pending_channel(), Some(dma_channel_id));

    let first_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_outcome.channel_id(), dma_channel_id);
    assert_eq!(second_outcome.remaining_transfer_unit_count(), 0);
    assert!(second_outcome.completed_channel_transfer());
    assert_eq!(read_halfword(&machine, 0x0300_0200), 0x1122);
    assert_eq!(read_halfword(&machine, 0x0300_0202), 0x3344);
    assert_no_pending_dma(&machine);
}

#[test]
fn cpu_memory_view_routes_special_dma_register_writes_through_machine_audio_bindings() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();
    write_word(&mut machine, 0x0200_0180, 0x1122_3344);
    write_word(&mut machine, 0x0200_0184, 0x5566_7788);
    write_word(&mut machine, 0x0200_0188, 0x99AA_BBCC);
    write_word(&mut machine, 0x0200_018C, 0xDDEE_FF00);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(source_lower_register_offset),
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_0180,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
                Arm7tdmiMemoryAccessWidth::Word,
                0x0400_00A0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset()),
                Arm7tdmiMemoryAccessWidth::Word,
                0xB640_0001,
            )
        })
        .unwrap();

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));

    let refill_request_outcome = machine.step(1).unwrap();

    assert!(
        refill_request_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(refill_request_outcome.special_dma_activation_count(), 1);
    assert_eq!(refill_request_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);
}

#[test]
fn machine_starts_and_finishes_master_multiplayer_transfers_through_the_serial_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    assert_eq!(machine.write_serial_control(0x6080).unwrap(), 0x608C);
    let started_port_state = machine.serial_port_state().unwrap();

    assert_eq!(started_port_state.mode(), GbaSerialMode::Multiplayer);
    assert_eq!(started_port_state.multiplayer_send_data(), 0xCAFE);
    assert_eq!(started_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
    assert!(started_port_state.transfer_in_progress());
    assert_eq!(started_port_state.remaining_transfer_cycle_count(), Some(31_976));
    assert!(!started_port_state.transfer_ready_to_finish());

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF);

    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0x4444],
            })
            .unwrap()
    );
    let completed_port_state = machine.serial_port_state().unwrap();

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            assert_eq!(register_bank.serial_control(), 0x600C);
            assert_eq!(register_bank.mode_control(), 0x0001);
            Ok(())
        })
        .unwrap();
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444);
    assert_eq!(completed_port_state.multiplayer_send_data(), 0xCAFE);
    assert_eq!(completed_port_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0x4444]);
    assert!(!completed_port_state.transfer_in_progress());
    assert_eq!(completed_port_state.remaining_transfer_cycle_count(), None);
}

#[test]
fn machine_reports_typed_active_serial_transfer_requests() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    machine.write_serial_control(0x2082).unwrap();

    let active_transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert_eq!(
        active_transfer,
        GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 0,
            send_data: 0xCAFE,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        }
    );
    assert!(!active_transfer.ready_to_finish());
}

#[test]
fn machine_activates_secondary_multiplayer_transfers_through_the_serial_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    assert_eq!(machine.set_serial_multiplayer_device_id(2).unwrap(), 2);
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    assert_eq!(machine.write_serial_control(0x2002).unwrap(), 0x202E);

    machine.activate_secondary_multiplayer_transfer().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 2,
            send_data: 0xCAFE,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.serial_control(), 0x20AE);
            Ok(())
        })
        .unwrap();
}

#[test]
fn machine_finishes_normal_32_serial_transfers_and_requests_serial_interrupts() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);
    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 })
            .unwrap()
    );
    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Normal32);
    assert_eq!(serial_port_state.normal_32_data(), 0x1122_3344);
    assert!(!serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), None);
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(256));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            assert_eq!(register_bank.serial_control(), 0x5006);
            Ok(())
        })
        .unwrap();
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIODATA32_LO_OFFSET), 0x3344);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIODATA32_HI_OFFSET), 0x1122);
}

#[test]
fn machine_finishes_serial_transfers_through_the_typed_completion_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 })
            .unwrap()
    );

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(machine.active_serial_transfer().unwrap(), None);
    assert_eq!(serial_port_state.normal_32_data(), 0x1122_3344);
    assert_eq!(serial_port_state.active_transfer(), None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            assert_eq!(register_bank.serial_control(), 0x5006);
            Ok(())
        })
        .unwrap();
}

#[test]
fn machine_serial_transfer_progress_can_be_advanced_without_bypassing_machine_ownership() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    assert_eq!(machine.write_serial_control(0x2082).unwrap(), 0x208A);

    assert!(!machine.advance_serial_transfer_cycles(8_000));
    let in_progress_state = machine.serial_port_state().unwrap();

    assert!(in_progress_state.transfer_in_progress());
    assert_eq!(in_progress_state.remaining_transfer_cycle_count(), Some(8_241));
    assert!(!in_progress_state.transfer_ready_to_finish());

    assert!(machine.advance_serial_transfer_cycles(8_241));
    let ready_state = machine.serial_port_state().unwrap();

    assert!(ready_state.transfer_in_progress());
    assert_eq!(ready_state.remaining_transfer_cycle_count(), Some(0));
    assert!(ready_state.transfer_ready_to_finish());

    assert!(
        !machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0x4444],
            })
            .unwrap()
    );
    let completed_state = machine.serial_port_state().unwrap();

    assert!(!completed_state.transfer_in_progress());
    assert_eq!(completed_state.remaining_transfer_cycle_count(), None);
    assert!(!completed_state.transfer_ready_to_finish());
}

#[test]
fn machine_step_advances_normal_serial_transfers() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);

    let first_step_outcome = machine.step(128).unwrap();
    let first_transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert!(first_step_outcome.serial_step_outcome().advanced_transfer());
    assert!(
        !first_step_outcome
            .serial_step_outcome()
            .transfer_ready_to_finish()
    );
    assert_eq!(
        first_transfer,
        GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 128,
            total_cycle_count: 256,
        }
    );

    let second_step_outcome = machine.step(128).unwrap();
    let second_transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert!(second_step_outcome.serial_step_outcome().advanced_transfer());
    assert!(
        second_step_outcome
            .serial_step_outcome()
            .transfer_ready_to_finish()
    );
    assert_eq!(
        second_transfer,
        GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 0,
            total_cycle_count: 256,
        }
    );
}

#[test]
fn machine_step_leaves_multiplayer_countdown_ownership_to_the_link_layer() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    assert_eq!(machine.write_serial_control(0x2082).unwrap(), 0x208A);

    let step_outcome = machine.step(16_241).unwrap();

    assert!(!step_outcome.serial_step_outcome().advanced_transfer());
    assert!(!step_outcome.serial_step_outcome().transfer_ready_to_finish());
    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 0,
            send_data: 0,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
}

#[test]
fn vblank_entry_activates_vblank_dma_channels() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0000, 0x6B6B);
    configure_dma_channel(&mut machine, GbaDmaChannelId::Dma0, 0x9000);

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, 0x0300_0000), 0x6B6B);
    assert_no_pending_dma(&machine);
}

#[test]
fn repeated_hblank_dma_is_serviced_for_each_hblank_edge_within_one_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0000, 0x1111);
    write_halfword(&mut machine, 0x0200_0002, 0x2222);
    configure_dma_channel(&mut machine, GbaDmaChannelId::Dma1, 0xA200);

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 2).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 2);
    assert_eq!(step_outcome.hblank_dma_activation_count(), 2);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 2);
    assert_eq!(read_halfword(&machine, 0x0300_0000), 0x1111);
    assert_eq!(read_halfword(&machine, 0x0300_0002), 0x2222);
    assert_no_pending_dma(&machine);
}

#[test]
fn timer_overflows_are_recorded_in_machine_step_outcomes() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x00C0)
        })
        .unwrap();

    let step_outcome = machine.step(1).unwrap();

    assert_eq!(
        step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        1
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0x0008);
            Ok(())
        })
        .unwrap();
}

#[test]
fn timer_overflows_drive_direct_sound_sampling_in_machine_step_outcomes() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0807_0605)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0C0B_0A09)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x100F_0E0D)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();

    let step_outcome = machine.step(4).unwrap();
    let channel_a_summary = step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(
        step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        2
    );
    assert_eq!(channel_a_summary.sample_count(), 2);
    assert_eq!(channel_a_summary.last_output_sample(), 2);
    assert!(channel_a_summary.dma_refill_requested());
    assert!(step_outcome.audio_step_outcome().any_dma_refill_requested());
    assert_eq!(step_outcome.special_dma_activation_count(), 0);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn audio_fifo_refill_requests_activate_the_bound_special_dma_channel_in_four_word_bursts() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_0100, 0x1122_3344);
    write_word(&mut machine, 0x0200_0104, 0x5566_7788);
    write_word(&mut machine, 0x0200_0108, 0x99AA_BBCC);
    write_word(&mut machine, 0x0200_010C, 0xDDEE_FF00);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0100, 0x0400_00A0, 1, 0xB640);

    let refill_request_outcome = machine.step(1).unwrap();

    assert!(
        refill_request_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(refill_request_outcome.special_dma_activation_count(), 1);
    assert_eq!(refill_request_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);

    let post_refill_audio_step_outcome = machine.step(4).unwrap();
    let channel_a_summary = post_refill_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(channel_a_summary.sample_count(), 4);
    assert_eq!(channel_a_summary.last_output_sample(), 0x44);
    assert_eq!(post_refill_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_refill_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn audio_fifo_refill_normalizes_special_dma_channels_that_do_not_program_fifo_safe_control_bits() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_0120, 0x1122_3344);
    write_word(&mut machine, 0x0200_0124, 0x5566_7788);
    write_word(&mut machine, 0x0200_0128, 0x99AA_BBCC);
    write_word(&mut machine, 0x0200_012C, 0xDDEE_FF00);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0120, 0x0400_00A0, 1, 0xB200);

    let refill_request_outcome = machine.step(1).unwrap();

    assert!(
        refill_request_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(refill_request_outcome.special_dma_activation_count(), 1);
    assert_eq!(refill_request_outcome.serviced_dma_transfer_count(), 4);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GbaDmaChannelId::Dma1.control_register_offset()))
                    .unwrap(),
                0xB200
            );
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);

    let post_refill_audio_step_outcome = machine.step(4).unwrap();
    let channel_a_summary = post_refill_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(channel_a_summary.sample_count(), 4);
    assert_eq!(channel_a_summary.last_output_sample(), 0x44);
    assert_eq!(post_refill_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_refill_audio_step_outcome.serviced_dma_transfer_count(), 0);
}

#[test]
fn audio_fifo_refill_ignores_dma3_special_timing_even_when_it_targets_fifo_a() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_0140, 0x1122_3344);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma3, 0x0200_0140, 0x0400_00A0, 1, 0xB640);

    let refill_request_outcome = machine.step(1).unwrap();

    assert!(
        refill_request_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(refill_request_outcome.special_dma_activation_count(), 0);
    assert_eq!(refill_request_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_immediate_dma_transfers_through_the_machine_memory_map() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0000, 0x1122);
    write_halfword(&mut machine, 0x0200_0002, 0x3344);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma0, 0x0200_0000)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma0, 0x0300_0000)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma0, 2)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma0, 0x8000)
        })
        .unwrap();

    let first_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(second_outcome.remaining_transfer_unit_count(), 0);
    assert!(second_outcome.completed_channel_transfer());
    assert_eq!(read_halfword(&machine, 0x0300_0000), 0x1122);
    assert_eq!(read_halfword(&machine, 0x0300_0002), 0x3344);
    assert_no_pending_dma(&machine);
}

#[test]
fn machine_step_services_pending_immediate_dma_before_executing_the_next_instruction() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma0;
    let instruction_address = 0x0200_0300;
    let source_address = 0x0200_0100;
    let destination_address = 0x0300_0100;

    write_word(&mut machine, source_address, 0x5566_7788);
    write_word(&mut machine, instruction_address, 0xE594_6000);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, dma_channel_id, source_address)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, dma_channel_id, destination_address)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, dma_channel_id, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, dma_channel_id, 0x8400)
        })
        .unwrap();

    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(4, destination_address))
        .unwrap();

    let step_outcome = machine.step(1).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x5566_7788);
    assert_eq!(
        machine
            .memory_map
            .load(destination_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn machine_step_services_cpu_triggered_immediate_dma_before_the_following_instruction() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma0;
    let instruction_address = 0x0200_0400;
    let source_address = 0x0200_0200;
    let destination_address = 0x0300_0200;
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();
    let dma_count_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x89AB_CDEF);
    write_word(&mut machine, instruction_address, 0xE581_0000);
    write_word(&mut machine, instruction_address + 4, 0xE582_4000);
    write_word(&mut machine, instruction_address + 8, 0xE583_5000);
    write_word(&mut machine, instruction_address + 12, 0xE594_6000);

    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(source_lower_register_offset))?;
            register_file.write_register(2, GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset))?;
            register_file.write_register(3, dma_count_register_address)?;
            register_file.write_register(4, destination_address)?;
            register_file.write_register(5, 0x8400_0001)
        })
        .unwrap();

    let (executed_instruction_count, serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 4);

    assert_eq!(executed_instruction_count, 4);
    assert_eq!(serviced_dma_transfer_count, 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x89AB_CDEF);
    assert_eq!(
        machine
            .memory_map
            .load(destination_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x89AB_CDEF
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn services_hblank_activated_dma_transfers_through_the_machine_memory_map() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0040, 0x7B7B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma1, 0x0200_0040)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma1, 0x0300_0040)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma1, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma1, 0xA000)
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, 0x0300_0040), 0x7B7B);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_fifo_targeted_special_dma_through_the_audio_controller() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_0080, 0x1122_3344);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma1, 0x0200_0080)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma1, 0x0400_00A0)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma1, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma1, 0xB640)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine
                    .dma_controller
                    .request_special(register_bank, GbaDmaChannelId::Dma1)?
            );
            Ok(())
        })
        .unwrap();

    let dma_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let first_audio_step_outcome = machine.step(1).unwrap();
    let continued_audio_step_outcome = machine.step(3).unwrap();
    let first_channel_a_summary = first_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let continued_channel_a_summary = continued_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(dma_transfer_outcome.destination_address(), 0x0400_00A0);
    assert_eq!(dma_transfer_outcome.transferred_value(), 0x1122_3344);
    assert!(dma_transfer_outcome.completed_channel_transfer());
    assert_eq!(first_channel_a_summary.sample_count(), 1);
    assert_eq!(first_channel_a_summary.last_output_sample(), 0x44);
    assert_eq!(continued_channel_a_summary.sample_count(), 3);
    assert_eq!(continued_channel_a_summary.last_output_sample(), 0x11);
    assert_no_pending_dma(&machine);
}

#[test]
fn reports_an_explicit_error_when_dma_targets_unsupported_detached_io_space() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0090, 0xABCD);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma0, 0x0200_0090)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma0, 0x0400_0130)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma0, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma0, 0x8000)
        })
        .unwrap();

    let detached_io_access_error = machine.service_next_dma_transfer().unwrap_err();

    assert_eq!(
        detached_io_access_error.message(),
        "gba machine DMA cannot write detached IO address 0x04000130; only Direct Sound FIFO word stores are currently supported"
    );
}

fn configure_dma_channel(
    machine: &mut GbaMachine,
    channel_id: GbaDmaChannelId,
    control_value: u16,
) {
    configure_dma_registers(machine, channel_id, 0x0200_0000, 0x0300_0000, 1, control_value);
}

fn configure_mode_3_identity_background(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0403)?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pd,
                0x0100,
            )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::X,
                    emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::Y,
                    emulation_gba_io::GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            Ok(())
        })
        .unwrap();
}

fn assert_no_pending_dma(machine: &GbaMachine) {
    assert_eq!(machine.dma_controller.pending_channel(), None);
}

fn configure_dma_registers(
    machine: &mut GbaMachine,
    channel_id: GbaDmaChannelId,
    source_address: u32,
    destination_address: u32,
    transfer_unit_count: u16,
    control_value: u16,
) {
    let dma_controller = &mut machine.dma_controller;
    let memory_map = &mut machine.memory_map;
    memory_map
        .with_io_register_bank_mut(|register_bank| {
            dma_controller.write_source_address(register_bank, channel_id, source_address)?;
            dma_controller.write_destination_address(register_bank, channel_id, destination_address)?;
            dma_controller.write_transfer_unit_count(register_bank, channel_id, transfer_unit_count)?;
            dma_controller.write_control(register_bank, channel_id, control_value)
        })
        .unwrap();
    let audio_dma_bindings = &mut machine.audio_dma_bindings;
    machine
        .memory_map
        .with_io_register_bank(|register_bank| refresh_audio_dma_binding_for_channel(register_bank, audio_dma_bindings, channel_id))
        .unwrap();
}

fn initialize_arm7tdmi_instruction_execution(
    machine: &mut GbaMachine,
    instruction_address: u32,
) {
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();
}

fn read_halfword(
    machine: &GbaMachine,
    address: u32,
) -> u16 {
    let lower_byte = machine.memory_map.read_u8(address).unwrap();
    let upper_byte = machine.memory_map.read_u8(address + 1).unwrap();

    u16::from_le_bytes([lower_byte, upper_byte])
}

fn write_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: u16,
) {
    let [lower_byte, upper_byte] = value.to_le_bytes();
    machine.memory_map.write_u8(address, lower_byte).unwrap();
    machine.memory_map.write_u8(address + 1, upper_byte).unwrap();
}

fn write_word(
    machine: &mut GbaMachine,
    address: u32,
    value: u32,
) {
    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    machine.memory_map.write_u8(address + 2, byte_2).unwrap();
    machine.memory_map.write_u8(address + 3, byte_3).unwrap();
}

fn read_io_halfword(
    machine: &GbaMachine,
    register_offset: u16,
) -> u16 {
    read_halfword(machine, 0x0400_0000 + u32::from(register_offset))
}

fn step_machine_until_executed_arm7tdmi_instruction_count(
    machine: &mut GbaMachine,
    target_instruction_count: u32,
) -> (u32, u32) {
    let mut executed_instruction_count = 0u32;
    let mut serviced_dma_transfer_count = 0u32;

    for _step_index in 0..256 {
        if executed_instruction_count >= target_instruction_count {
            break;
        }

        let step_outcome = machine.step(1).unwrap();
        executed_instruction_count += step_outcome.executed_arm7tdmi_instruction_count();
        serviced_dma_transfer_count += step_outcome.serviced_dma_transfer_count();
    }

    assert_eq!(executed_instruction_count, target_instruction_count);
    (executed_instruction_count, serviced_dma_transfer_count)
}
