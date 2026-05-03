use common_types::FrameIndex;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_input::{GBA_KEY_MASK, GbaKey};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG2VOFS_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET,
    GBA_IO_REGISTER_BG3X_LO_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET,
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET,
    GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaBackgroundId, GbaBackgroundOffsetAxis, GbaBlendEffect, GbaColorEffectTarget, GbaWindowAxis, GbaWindowControlRegion,
    GbaWindowId,
};
use emulation_gba_ppu::{GbaPpuBitmapColorRun, GbaPpuColor, GbaPpuScanlineOutput};

use super::super::GbaMachine;
use super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, configure_mode_3_identity_background,
    initialize_arm7tdmi_instruction_execution, read_halfword, read_io_halfword, write_word,
};

const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;
const GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;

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
    let first_scanline_runs = visible_frame.scanline_bitmap_color_runs(0).unwrap();
    let second_scanline_runs = visible_frame.scanline_bitmap_color_runs(1).unwrap();
    assert_eq!(first_scanline_runs.len(), 2);
    assert_eq!(first_scanline_runs[0].start_pixel(), 0);
    assert_eq!(first_scanline_runs[0].end_pixel(), 1);
    assert_eq!(first_scanline_runs[0].color(), GbaPpuColor::new(0x001F));
    assert_eq!(first_scanline_runs[1].start_pixel(), 1);
    assert_eq!(first_scanline_runs[1].end_pixel(), 240);
    assert_eq!(first_scanline_runs[1].color(), GbaPpuColor::new(0));
    assert_eq!(second_scanline_runs.len(), 2);
    assert_eq!(second_scanline_runs[0].start_pixel(), 0);
    assert_eq!(second_scanline_runs[0].end_pixel(), 1);
    assert_eq!(second_scanline_runs[0].color(), GbaPpuColor::new(0x03E0));
    assert_eq!(second_scanline_runs[1].start_pixel(), 1);
    assert_eq!(second_scanline_runs[1].end_pixel(), 240);
    assert_eq!(second_scanline_runs[1].color(), GbaPpuColor::new(0));
}

#[test]
fn machine_visible_and_completed_frames_capture_white_pixels_while_forced_blank_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    configure_mode_3_identity_background(&mut machine);
    machine.memory_map.write_video_ram_halfword(0, 0x001F).unwrap();
    machine
        .memory_map
        .write_video_ram_halfword(159u32 * 240 * 2, 0x03E0)
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0483)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.completed_frame_handoff_count(), 1);
    assert_eq!(machine.visible_frame().captured_scanline_count(), 160);
    assert_eq!(machine.visible_frame().color(0, 0), Some(GbaPpuColor::new(0x7FFF)));
    assert_eq!(machine.visible_frame().color(159, 0), Some(GbaPpuColor::new(0x7FFF)));
    assert_eq!(
        machine.visible_frame().scanline_bitmap_color_runs(0).unwrap(),
        &[GbaPpuBitmapColorRun::new(0, 240, GbaPpuColor::new(0x7FFF))]
    );
    assert_eq!(machine.completed_frame().unwrap().visible_frame().color(0, 0), Some(GbaPpuColor::new(0x7FFF)));
    assert_eq!(machine.completed_frame().unwrap().visible_frame().color(159, 0), Some(GbaPpuColor::new(0x7FFF)));
}

#[test]
fn machine_visible_frame_is_cleared_when_the_ppu_starts_a_new_frame() {
    let mut machine = GbaMachine::new().unwrap();
    machine.memory_map.write_palette_entry(0, 0x4210).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0000)?;
            Ok(())
        })
        .unwrap();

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
fn machine_display_state_reports_current_display_registers_and_backdrop_color() {
    let mut machine = GbaMachine::new().unwrap();
    machine.memory_map.write_palette_entry(0, 0x7FFF).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0xB595)?;
            register_bank.set_display_status_value(0x0336);
            register_bank.set_vertical_count_value(44);
            Ok(())
        })
        .unwrap();

    let display_state = machine.display_state().unwrap();

    assert_eq!(display_state.display_control_raw_value(), 0xB595);
    assert_eq!(display_state.display_status_raw_value(), 0x0336);
    assert_eq!(display_state.vertical_count(), 44);
    assert_eq!(display_state.backdrop_color_raw_value(), 0x7FFF);
    assert_eq!(display_state.display_mode(), 5);
    assert!(display_state.frame_select());
    assert!(display_state.forced_blank());
    assert_eq!(display_state.blend_effect_label(), "none");
    assert!(!display_state.blend_effect_active());
    assert!(display_state.background_0_enabled());
    assert!(!display_state.background_1_enabled());
    assert!(display_state.background_2_enabled());
    assert!(!display_state.background_3_enabled());
    assert!(display_state.objects_enabled());
    assert!(display_state.window_0_enabled());
    assert!(!display_state.window_1_enabled());
    assert!(display_state.object_window_enabled());
    assert_eq!(display_state.bitmap_direct_scanline_path_label(), "miss");
    assert_eq!(display_state.bitmap_direct_scanline_miss_reason_label(), Some("window_enabled"));
}

#[test]
fn machine_runtime_state_reports_current_cpu_and_irq_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
    machine.pending_no_bios_intr_wait_interrupt_mask = Some(GbaInterruptKind::VBlank.bit_mask());
    write_word(
        &mut machine,
        GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
        GbaInterruptKind::Timer0.bit_mask().into(),
    );
    write_word(&mut machine, GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, 0x0300_004C);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_irq_disabled(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VBlank.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1)
        })
        .unwrap();

    let runtime_state = machine.runtime_state().unwrap();

    assert!(runtime_state.execution_enabled());
    assert_eq!(runtime_state.current_instruction_address(), Some(0x0800_0100));
    assert_eq!(runtime_state.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(format!("{:?}", runtime_state.privilege_mode()), "System");
    assert!(runtime_state.irq_disabled());
    assert_eq!(format!("{:?}", runtime_state.low_power_state()), "Some(Halt)");
    assert_eq!(
        runtime_state.pending_no_bios_intr_wait_interrupt_mask(),
        Some(GbaInterruptKind::VBlank.bit_mask())
    );
    assert_eq!(runtime_state.no_bios_irq_acknowledge_flags_raw_value(), GbaInterruptKind::Timer0.bit_mask());
    assert_eq!(runtime_state.no_bios_irq_handler_pointer_raw_value(), 0x0300_004C);
    assert_eq!(runtime_state.master_interrupt_enable_raw_value(), 1);
    assert_eq!(runtime_state.interrupt_enable_raw_value(), GbaInterruptKind::VBlank.bit_mask());
    assert_eq!(runtime_state.interrupt_request_raw_value(), GbaInterruptKind::Timer0.bit_mask());
    assert_eq!(runtime_state.post_boot_flag(), 1);
}

#[test]
fn vblank_event_completes_pending_no_bios_vblank_intr_wait_even_when_vblank_irq_is_masked() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
    machine.pending_no_bios_intr_wait_interrupt_mask = Some(GbaInterruptKind::VBlank.bit_mask());
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.completed_frame_handoff_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS), 0);
}

#[test]
fn vblank_event_completes_pending_no_bios_vblank_intr_wait_when_dispstat_does_not_request_irqs() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
    machine.pending_no_bios_intr_wait_interrupt_mask = Some(GbaInterruptKind::VBlank.bit_mask());
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.completed_frame_handoff_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS), 0);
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
fn cpu_polling_vcount_observes_ppu_progress_within_one_machine_step() {
    const PROGRAM_START_ADDRESS: u32 = 0x0200_0000;
    const SENTINEL_ADDRESS: u32 = 0x0200_0040;
    const PROGRAM_STEP_CYCLE_COUNT: u32 = GBA_PPU_SCANLINE_CYCLE_COUNT * 160;

    let mut machine = GbaMachine::new().unwrap();

    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x00, 0xE59F_0018);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x04, 0xE5D0_1000);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x08, 0xE351_009F);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x0C, 0x1AFF_FFFC);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x10, 0xE3A0_205A);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x14, 0xE59F_3008);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x18, 0xE5C3_2000);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x1C, 0xEAFF_FFFE);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x20, GBA_IO_START_ADDRESS + 0x0006);
    write_word(&mut machine, PROGRAM_START_ADDRESS + 0x24, SENTINEL_ADDRESS);
    initialize_arm7tdmi_instruction_execution(&mut machine, PROGRAM_START_ADDRESS);

    machine.step(PROGRAM_STEP_CYCLE_COUNT).unwrap();

    assert_eq!(read_halfword(&machine, SENTINEL_ADDRESS), 0x005A);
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
