use common_types::ScratchVec;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_audio::{GbaAudioDirectSoundChannelId, GbaAudioStereoSample};
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET,
    GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SIODATA8_OFFSET,
    GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET, GBA_IO_REGISTER_SIOMULTI0_OFFSET,
    GBA_IO_REGISTER_SIOMULTI1_OFFSET, GBA_IO_REGISTER_SIOMULTI2_OFFSET, GBA_IO_REGISTER_SIOMULTI3_OFFSET, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET,
    GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET,
};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode, GbaSerialTransferCompletion, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{GBA_IO_START_ADDRESS, assert_no_pending_dma, read_halfword, read_io_halfword, write_halfword, write_word};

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
fn cpu_memory_view_routes_wave_ram_word_writes_through_audio_mmio_dispatch() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0000,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x1122_3344,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0040,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x5566_7788,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0000,
            )
        })
        .unwrap();

    let visible_wave_ram_word = machine
        .with_arm7tdmi_memory(|memory| {
            memory.load(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
            )
        })
        .unwrap();

    assert_eq!(visible_wave_ram_word, 0x1122_3344);
}

#[test]
fn cpu_memory_view_routes_sound3_byte_writes_without_losing_write_only_audio_state() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x34,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x60,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x56,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xC2,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0084);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET), 0x6000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET), 0x4000);
}

#[test]
fn cpu_memory_view_routes_sound2_control_byte_writes_into_the_audio_runtime_and_mixer() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x2070,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0001,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xF0C0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x87,
            )
        })
        .unwrap();

    machine.step(4).unwrap();

    let mixed_sample = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            machine
                .audio_controller
                .current_mixed_stereo_sample(register_bank)
        })
        .unwrap();

    assert_eq!(mixed_sample, GbaAudioStereoSample::new(5_760, 0));
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0082);
}

#[test]
fn cpu_memory_view_routes_sound1_control_byte_writes_into_the_audio_runtime_and_mixer() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x1070,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0001,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0000,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xF0C0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x87,
            )
        })
        .unwrap();

    machine.step(4).unwrap();

    let mixed_sample = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            machine
                .audio_controller
                .current_mixed_stereo_sample(register_bank)
        })
        .unwrap();

    assert_eq!(mixed_sample, GbaAudioStereoSample::new(5_760, 0));
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0081);
}

#[test]
fn cpu_memory_view_routes_sound4_control_byte_writes_into_the_audio_runtime_and_mixer() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x8070,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0001,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x00,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xF0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x00,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET + 1),
                Arm7tdmiMemoryAccessWidth::Byte,
                0x80,
            )
        })
        .unwrap();

    machine.step(8).unwrap();

    let mixed_sample = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            machine
                .audio_controller
                .current_mixed_stereo_sample(register_bank)
        })
        .unwrap();

    assert_eq!(mixed_sample, GbaAudioStereoSample::new(5_760, 0));
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET), 0xF000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0088);
}

#[test]
fn machine_step_advances_the_sound3_wave_channel_runtime() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x00C0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x0000_00F0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x2000,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x87FF,
            )
        })
        .unwrap();

    machine.step(8).unwrap();

    assert_eq!(machine.audio_controller.wave_channel_output_sample(), 0x0F);
}

#[test]
fn machine_step_expires_sound3_length_and_clears_the_visible_channel_status_bit() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x00FF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xC000,
            )
        })
        .unwrap();

    machine.step(32_768).unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0080);
}

#[test]
fn machine_step_updates_the_current_mixed_audio_sample_from_wave_and_direct_sound_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFF8);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0400,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0207,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x00C0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x0000_00F0,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x2000,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x87FF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_FIFO_A_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x0000_0044,
            )
        })
        .unwrap();

    machine.step(8).unwrap();

    let mixed_sample = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            machine
                .audio_controller
                .current_mixed_stereo_sample(register_bank)
        })
        .unwrap();

    assert_eq!(mixed_sample, GbaAudioStereoSample::new(13_056, 2_880));
}

#[test]
fn machine_step_reports_produced_audio_samples_from_the_audio_output_seam() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_direct_sound_control(register_bank, 0x0304)?;
            machine
                .audio_controller
                .write_bias_control(register_bank, 0x4000)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0000_0020)?;
            machine
                .timer_controller
                .write_reload(GbaTimerId::Timer0, 0xFFFF);
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            let mut timer_overflow_cycle_count_scratch = ScratchVec::new();
            let seed_timer_step_chunk = machine
                .timer_controller
                .step_into_scratch(register_bank, 1, &mut timer_overflow_cycle_count_scratch)?;
            machine
                .audio_controller
                .sample_timer_overflow_chunk(register_bank, seed_timer_step_chunk, timer_overflow_cycle_count_scratch.as_slice())?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0000)
        })
        .unwrap();

    let expected_sample = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            machine
                .audio_controller
                .current_mixed_stereo_sample(register_bank)
        })
        .unwrap();

    let step_outcome = machine.step(256).unwrap();

    assert_eq!(step_outcome.audio_step_outcome().produced_stereo_samples(), &[expected_sample]);
}

#[test]
fn cpu_memory_view_routes_master_audio_disable_through_audio_mmio_dispatch_side_effects() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET), 0xFFFF)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0xFFFF)?;
            machine
                .audio_controller
                .write_direct_sound_control(register_bank, 0x770F)?;
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0000,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x7700);
}

#[test]
fn cpu_memory_view_ignores_psg_and_soundcnt_lo_writes_while_master_audio_is_disabled() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xFFFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Byte,
                0xFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xFFFF,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0003,
            )
        })
        .unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x0003);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0000);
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
fn machine_multiplayer_device_id_writes_mask_to_the_two_bit_hardware_field() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(3).unwrap();
    machine.write_serial_control(0x2000).unwrap();

    assert_eq!(machine.set_serial_multiplayer_device_id(4).unwrap(), 0);

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Multiplayer);
    assert_eq!(serial_port_state.multiplayer_device_id(), 0);
    assert_eq!(serial_port_state.connected_device_count(), 3);
    assert!(serial_port_state.multiplayer_ready());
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
    assert!(machine.advance_serial_transfer_cycles(31_976));

    assert!(
        machine
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0x4444],
                },
                None
            )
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
fn machine_same_mode_multiplayer_control_rewrites_preserve_active_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(1).unwrap();
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    machine.write_serial_control(0x2082).unwrap();

    let initial_port_state = machine.serial_port_state().unwrap();
    let initial_generation = initial_port_state.active_transfer_generation().unwrap();

    machine.write_serial_control(0x2083).unwrap();

    let reconfigured_port_state = machine.serial_port_state().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 0,
            send_data: 0xCAFE,
            remaining_cycle_count: 10_998,
            total_cycle_count: 10_998,
        })
    );
    assert_eq!(reconfigured_port_state.active_transfer_generation(), Some(initial_generation));
    assert_eq!(reconfigured_port_state.configured_transfer_cycle_count(), Some(5_755));
}

#[test]
fn machine_activates_secondary_multiplayer_transfers_through_the_serial_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    assert_eq!(machine.set_serial_multiplayer_device_id(2).unwrap(), 2);
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    assert_eq!(machine.write_serial_control(0x2002).unwrap(), 0x202E);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444)?;
            Ok(())
        })
        .unwrap();

    machine.activate_secondary_multiplayer_transfer().unwrap();
    let started_port_state = machine.serial_port_state().unwrap();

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
    assert!(started_port_state.multiplayer_ready());
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.serial_control(), 0x20AE);
            assert_eq!(register_bank.mode_control(), 0x0004);
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(started_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
}

#[test]
fn machine_secondary_multiplayer_cycle_count_activation_applies_raw_start_side_effects() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    assert_eq!(machine.set_serial_multiplayer_device_id(2).unwrap(), 2);
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    assert_eq!(machine.write_serial_control(0x2000).unwrap(), 0x202C);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.set_serial_control_register_value(0x2002);
            register_bank.set_mode_control_register_value(0x0000);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444)?;
            Ok(())
        })
        .unwrap();

    machine
        .activate_secondary_multiplayer_transfer_with_cycle_count(5_755)
        .unwrap();
    let started_port_state = machine.serial_port_state().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 2,
            send_data: 0xCAFE,
            remaining_cycle_count: 5_755,
            total_cycle_count: 5_755,
        })
    );
    assert_eq!(started_port_state.configured_transfer_cycle_count(), Some(16_241));
    assert_eq!(started_port_state.transfer_cycle_count(), Some(5_755));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.serial_control(), 0x20AE);
            assert_eq!(register_bank.mode_control(), 0x0004);
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(started_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
}

#[test]
fn machine_raw_secondary_multiplayer_busy_writes_reset_receive_registers_and_pull_clock_low() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    assert_eq!(machine.set_serial_multiplayer_device_id(2).unwrap(), 2);
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444)?;
            Ok(())
        })
        .unwrap();

    assert_eq!(machine.write_serial_control(0x2082).unwrap(), 0x20AE);
    let started_port_state = machine.serial_port_state().unwrap();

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
            assert_eq!(register_bank.mode_control(), 0x0004);
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            assert_eq!(
                register_bank
                    .read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET))
                    .unwrap(),
                0xFFFF
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(started_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
}

#[test]
fn machine_finishes_normal_8_serial_transfers_and_requests_serial_interrupts() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();
    assert!(machine.advance_serial_transfer_cycles(64));
    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal8 { received_value: 0x12 }, None)
            .unwrap()
    );
    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Normal8);
    assert_eq!(serial_port_state.normal_8_data(), 0x12);
    assert!(!serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), None);
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(64));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIODATA8_OFFSET), 0x0012);
}

#[test]
fn machine_finishes_normal_32_serial_transfers_and_requests_serial_interrupts() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);
    assert!(machine.advance_serial_transfer_cycles(256));
    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 }, None,)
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
fn machine_reports_typed_active_normal_8_serial_transfer_requests() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();

    let active_transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert_eq!(
        active_transfer,
        GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        }
    );
    assert!(!active_transfer.ready_to_finish());
}

#[test]
fn machine_same_mode_normal_8_control_rewrites_preserve_active_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();

    let initial_generation = machine
        .serial_port_state()
        .unwrap()
        .active_transfer_generation()
        .unwrap();

    machine.write_serial_control(0x4080).unwrap();

    let reconfigured_port_state = machine.serial_port_state().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(reconfigured_port_state.active_transfer_generation(), Some(initial_generation));
    assert_eq!(reconfigured_port_state.configured_transfer_cycle_count(), Some(512));
}

#[test]
fn machine_finishes_normal_8_transfers_through_the_typed_completion_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert!(machine.advance_serial_transfer_cycles(64));
    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal8 { received_value: 0x12 }, None)
            .unwrap()
    );

    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(machine.active_serial_transfer().unwrap(), None);
    assert_eq!(serial_port_state.normal_8_data(), 0x12);
    assert_eq!(serial_port_state.active_transfer(), None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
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
    assert!(machine.advance_serial_transfer_cycles(256));
    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 }, None,)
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
fn machine_rejects_serial_completion_before_the_transfer_is_ready() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();

    let completion_error = machine
        .finish_serial_transfer(GbaSerialTransferCompletion::Normal8 { received_value: 0x12 }, None)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba serial transfer completion for Normal8 was requested 64 cycles before the transfer became ready"
    );
}

#[test]
fn machine_same_mode_normal_32_control_rewrites_preserve_active_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);

    let initial_generation = machine
        .serial_port_state()
        .unwrap()
        .active_transfer_generation()
        .unwrap();

    machine.write_serial_control(0x5080).unwrap();

    let reconfigured_port_state = machine.serial_port_state().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
    assert_eq!(reconfigured_port_state.active_transfer_generation(), Some(initial_generation));
    assert_eq!(reconfigured_port_state.configured_transfer_cycle_count(), Some(2_048));
}

#[test]
fn machine_activates_secondary_normal_8_transfers_through_the_serial_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4000).unwrap();

    machine.activate_secondary_normal_transfer(64).unwrap();
    let started_port_state = machine.serial_port_state().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(started_port_state.mode(), GbaSerialMode::Normal8);
    assert!(started_port_state.transfer_in_progress());
    assert_eq!(started_port_state.remaining_transfer_cycle_count(), Some(64));
    assert_eq!(started_port_state.normal_8_data(), 0x7A);
}

#[test]
fn machine_secondary_normal_8_activation_applies_raw_start_side_effects() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.set_serial_control_register_value(0x4001);
            Ok(())
        })
        .unwrap();

    machine.activate_secondary_normal_transfer(64).unwrap();
    let started_port_state = machine.serial_port_state().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOCNT_OFFSET), 0x4085);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_RCNT_OFFSET), 0x0001);
    assert_eq!(started_port_state.mode(), GbaSerialMode::Normal8);
    assert!(started_port_state.transfer_in_progress());
    assert_eq!(started_port_state.remaining_transfer_cycle_count(), Some(64));
    assert_eq!(started_port_state.normal_8_data(), 0x7A);
}

#[test]
fn machine_activates_secondary_normal_32_transfers_through_the_serial_seam() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5000).unwrap(), 0x5004);

    machine.activate_secondary_normal_transfer(256).unwrap();
    let started_port_state = machine.serial_port_state().unwrap();

    assert_eq!(
        machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SIOCNT_OFFSET), 0x5084);
    assert_eq!(started_port_state.mode(), GbaSerialMode::Normal32);
    assert!(started_port_state.transfer_in_progress());
    assert_eq!(started_port_state.remaining_transfer_cycle_count(), Some(256));
    assert_eq!(started_port_state.normal_32_data(), 0x5566_7788);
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
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0x4444],
                },
                None
            )
            .unwrap()
    );
    let completed_state = machine.serial_port_state().unwrap();

    assert!(!completed_state.transfer_in_progress());
    assert_eq!(completed_state.remaining_transfer_cycle_count(), None);
    assert!(!completed_state.transfer_ready_to_finish());
}

#[test]
fn machine_step_advances_normal_8_serial_transfers() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();

    let first_step_outcome = machine.step(32).unwrap();
    let first_transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert!(first_step_outcome.serial_step_outcome().advanced_transfer());
    assert!(
        !first_step_outcome
            .serial_step_outcome()
            .transfer_ready_to_finish()
    );
    assert_eq!(
        first_step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        None
    );
    assert_eq!(
        first_transfer,
        GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 32,
            total_cycle_count: 64,
        }
    );

    let second_step_outcome = machine.step(32).unwrap();
    let second_transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert!(second_step_outcome.serial_step_outcome().advanced_transfer());
    assert!(
        second_step_outcome
            .serial_step_outcome()
            .transfer_ready_to_finish()
    );
    assert_eq!(
        second_step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(0)
    );
    assert_eq!(
        second_transfer,
        GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 0,
            total_cycle_count: 64,
        }
    );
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
        first_step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        None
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
        second_step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(0)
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
fn machine_step_reports_remaining_cycles_after_local_normal_8_serial_transfer_reaches_ready_state() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();

    let step_outcome = machine.step(67).unwrap();
    let transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert!(step_outcome.serial_step_outcome().advanced_transfer());
    assert!(step_outcome.serial_step_outcome().transfer_ready_to_finish());
    assert_eq!(
        step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        transfer,
        GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 0,
            total_cycle_count: 64,
        }
    );
}

#[test]
fn machine_step_reports_remaining_cycles_after_local_serial_transfer_reaches_ready_state() {
    let mut machine = GbaMachine::new().unwrap();

    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);

    let step_outcome = machine.step(259).unwrap();
    let transfer = machine.active_serial_transfer().unwrap().unwrap();

    assert!(step_outcome.serial_step_outcome().advanced_transfer());
    assert!(step_outcome.serial_step_outcome().transfer_ready_to_finish());
    assert_eq!(
        step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        transfer,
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
