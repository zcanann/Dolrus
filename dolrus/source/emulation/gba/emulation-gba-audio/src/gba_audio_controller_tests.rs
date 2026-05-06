use common_errors::DolrusError;
use common_types::ScratchVec;
use emulation_gba_io::{
    GBA_IO_REGISTER_FIFO_A_HI_OFFSET, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, GbaIoRegisterBank,
};
use emulation_gba_timers::{GbaTimerController, GbaTimerId, GbaTimerStepChunk};

use crate::{
    GbaAudioBiasControl, GbaAudioController, GbaAudioDirectSoundChannelId, GbaAudioDirectSoundControl, GbaAudioEnableControl, GbaAudioStereoSample,
    GbaAudioTimerStepOutcome,
};

#[test]
fn parses_direct_sound_control_enable_and_bias_bits() {
    let direct_sound_control = GbaAudioDirectSoundControl::new(0x730D);
    let enable_control = GbaAudioEnableControl::new(0x008F);
    let bias_control = GbaAudioBiasControl::new(0x8200);

    assert_eq!(direct_sound_control.psg_master_volume(), 1);
    assert!(direct_sound_control.direct_sound_channel_full_volume(GbaAudioDirectSoundChannelId::ChannelA));
    assert!(direct_sound_control.direct_sound_right_enabled(GbaAudioDirectSoundChannelId::ChannelA));
    assert!(direct_sound_control.direct_sound_left_enabled(GbaAudioDirectSoundChannelId::ChannelA));
    assert_eq!(direct_sound_control.timer_id(GbaAudioDirectSoundChannelId::ChannelA), GbaTimerId::Timer0);
    assert_eq!(direct_sound_control.timer_id(GbaAudioDirectSoundChannelId::ChannelB), GbaTimerId::Timer1);
    assert!(enable_control.master_enabled());
    assert_eq!(enable_control.active_psg_channel_mask(), 0x0F);
    assert_eq!(bias_control.bias_level(), 0x0200);
    assert_eq!(bias_control.resolution(), 2);
    assert_eq!(bias_control.sample_interval_cycle_count(), 0x0080);
    assert_eq!(bias_control.frame_sample_count(), 8);
}

#[test]
fn resets_direct_sound_fifo_queues_from_write_only_soundcnt_hi_bits() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x0807_0605)
        .unwrap();

    let stored_control = audio_controller
        .write_direct_sound_control(&mut register_bank, 0x8800)
        .unwrap();
    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    let audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();
    let channel_a_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let channel_b_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(stored_control.raw_value(), 0x0000);
    assert_eq!(channel_a_summary.last_output_sample(), 0);
    assert_eq!(channel_b_summary.last_output_sample(), 0);
}

#[test]
fn disabling_master_audio_clears_mgba_visible_audio_register_state_but_preserves_direct_sound_high_bits() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET), 0xFFFF)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0xFFFF)
        .unwrap();
    audio_controller
        .write_direct_sound_control(&mut register_bank, 0x770F)
        .unwrap();
    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();

    let disabled_enable_control = audio_controller
        .write_enable_control(&mut register_bank, 0x0000)
        .unwrap();

    assert_eq!(disabled_enable_control.raw_value(), 0x0000);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        audio_controller
            .read_direct_sound_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x7700
    );
}

#[test]
fn audio_mmio_halfword_writes_route_control_and_bias_registers_through_the_audio_controller() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, 0xFFFF)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, 0xFFFF)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0x0800)
        .unwrap();
    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    let audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();
    let channel_a_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))
            .unwrap(),
        0x0080
    );
    assert_eq!(
        audio_controller
            .read_bias_control(&register_bank)
            .unwrap()
            .raw_value(),
        0xC3FE
    );
    assert_eq!(channel_a_summary.sample_count(), 1);
    assert_eq!(channel_a_summary.last_output_sample(), 0);
}

#[test]
fn audio_mmio_halfword_writes_accept_passthrough_psg_control_registers() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, 0xFFFF)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, 0xFFFF)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET))
            .unwrap(),
        0x007F
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET))
            .unwrap(),
        0xFF77
    );
}

#[test]
fn audio_mmio_ignores_psg_and_soundcnt_lo_writes_while_master_audio_is_disabled() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, 0xFFFF)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0xFF)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, 0xFFFF)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0x0003)
        .unwrap();

    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))
            .unwrap(),
        0x0003
    );
}

#[test]
fn sound1_restart_sets_channel_one_status_and_captures_hidden_frequency_and_sweep_state() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, 0x0011)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, 0xC200)
        .unwrap();

    let playback_state = audio_controller.sound1_square_channel_playback_state();

    assert_eq!(playback_state.length_counter(), 64);
    assert_eq!(playback_state.rate(), 0x0200);
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(audio_controller.sound1_square_channel_output_sample(), 0);
    assert!(audio_controller.sound1_square_channel_sweep_state().occurred());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0081
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET))
            .unwrap(),
        0x0011
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn sound1_control_x_byte_writes_preserve_hidden_frequency_fields() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, 0x0011)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, 0x00)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET + 1, 0xC2)
        .unwrap();

    let playback_state = audio_controller.sound1_square_channel_playback_state();

    assert_eq!(playback_state.rate(), 0x0200);
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0081
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn advancing_psg_runtime_cycles_advances_sound1_square_wave_and_routes_it_through_the_psg_mixer() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, 0x1070)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0x0001)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, 0x87FF)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 4)
        .unwrap();

    assert_eq!(
        audio_controller
            .sound1_square_channel_runtime()
            .current_duty_step_index(),
        1
    );
    assert_eq!(audio_controller.sound1_square_channel_output_sample(), 0x0F);
    assert_eq!(
        audio_controller
            .current_mixed_stereo_sample(&register_bank)
            .unwrap(),
        GbaAudioStereoSample::new(5_760, 0)
    );
}

#[test]
fn frame_sequencer_sweep_clock_updates_sound1_frequency_without_disabling_valid_rates() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, 0x0011)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, 0xC200)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 98_304)
        .unwrap();

    assert_eq!(audio_controller.sound1_square_channel_playback_state().rate(), 0x0300);
    assert!(
        audio_controller
            .sound1_square_channel_playback_state()
            .playing()
    );
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0081
    );
}

#[test]
fn frame_sequencer_sweep_clock_disables_sound1_when_the_second_overflow_check_fails() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, 0x0011)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, 0xC400)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 98_304)
        .unwrap();

    assert_eq!(audio_controller.sound1_square_channel_playback_state().rate(), 0x0600);
    assert!(
        !audio_controller
            .sound1_square_channel_playback_state()
            .playing()
    );
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0080
    );
}

#[test]
fn sound2_restart_sets_channel_two_status_and_captures_write_only_frequency_fields() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, 0xC7FF)
        .unwrap();

    let playback_state = audio_controller.sound2_square_channel_playback_state();

    assert_eq!(playback_state.length_counter(), 64);
    assert_eq!(playback_state.rate(), 0x07FF);
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(audio_controller.sound2_square_channel_output_sample(), 0);
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0082
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn sound2_control_hi_byte_writes_preserve_write_only_frequency_fields() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, 0xFF)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET + 1, 0xC7)
        .unwrap();

    let playback_state = audio_controller.sound2_square_channel_playback_state();

    assert_eq!(playback_state.rate(), 0x07FF);
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0082
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn advancing_psg_runtime_cycles_advances_sound2_square_wave_and_routes_it_through_the_psg_mixer() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, 0x2070)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0x0001)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, 0xF0C0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, 0x87FF)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 4)
        .unwrap();

    assert_eq!(
        audio_controller
            .sound2_square_channel_runtime()
            .current_duty_step_index(),
        1
    );
    assert_eq!(audio_controller.sound2_square_channel_output_sample(), 0x0F);
    assert_eq!(
        audio_controller
            .current_mixed_stereo_sample(&register_bank)
            .unwrap(),
        GbaAudioStereoSample::new(5_760, 0)
    );
}

#[test]
fn sound4_restart_sets_channel_four_status_and_captures_write_only_length_bits() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, 0xF000)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, 0xC000)
        .unwrap();

    let playback_state = audio_controller.sound4_noise_channel_playback_state();

    assert_eq!(playback_state.length_counter(), 64);
    assert_eq!(playback_state.current_volume(), 0x0F);
    assert_eq!(playback_state.dividing_ratio(), 0);
    assert_eq!(playback_state.shift_clock_frequency(), 0);
    assert!(!playback_state.seven_bit_counter_mode());
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(audio_controller.sound4_noise_channel_output_sample(), 0);
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0088
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET))
            .unwrap(),
        0xF000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn sound4_control_byte_writes_preserve_hidden_length_and_noise_parameters() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, 0x3C)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET + 1, 0xF0)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, 0x08)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET + 1, 0xC0)
        .unwrap();

    let playback_state = audio_controller.sound4_noise_channel_playback_state();

    assert_eq!(playback_state.length_counter(), 4);
    assert_eq!(playback_state.dividing_ratio(), 0);
    assert_eq!(playback_state.shift_clock_frequency(), 0);
    assert!(playback_state.seven_bit_counter_mode());
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0088
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET))
            .unwrap(),
        0xF000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET))
            .unwrap(),
        0x4008
    );
}

#[test]
fn advancing_psg_runtime_cycles_advances_sound4_noise_and_routes_it_through_the_psg_mixer() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, 0x8070)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0x0001)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, 0xF000)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, 0x8000)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 8)
        .unwrap();

    assert_eq!(audio_controller.sound4_noise_channel_output_sample(), 0x0F);
    assert_eq!(
        audio_controller
            .sound4_noise_channel_runtime()
            .cycles_until_next_noise_step(),
        Some(8)
    );
    assert_eq!(
        audio_controller
            .current_mixed_stereo_sample(&register_bank)
            .unwrap(),
        GbaAudioStereoSample::new(5_760, 0)
    );
}

#[test]
fn frame_sequencer_length_clock_expires_sound4_and_clears_the_visible_channel_status_bit() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, 0xF03F)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, 0xC000)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 32_768)
        .unwrap();

    assert!(!audio_controller.sound4_noise_channel_playback_state().playing());
    assert_eq!(audio_controller.sound4_noise_channel_output_sample(), 0);
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0080
    );
}

#[test]
fn wave_channel_restart_sets_channel_three_status_and_captures_write_only_halfword_fields() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0xC042)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0xC123)
        .unwrap();

    let playback_state = audio_controller.wave_channel_playback_state();

    assert_eq!(playback_state.length_counter(), 0x00BE);
    assert_eq!(playback_state.rate(), 0x0123);
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0084
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET))
            .unwrap(),
        0xC000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn frame_sequencer_length_clock_expires_sound2_and_clears_the_channel_status_bit() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, 0xF0FF)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, 0xC7FF)
        .unwrap();

    assert_eq!(
        audio_controller
            .sound2_square_channel_playback_state()
            .length_counter(),
        1
    );
    assert!(
        audio_controller
            .sound2_square_channel_playback_state()
            .playing()
    );

    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 32_768)
        .unwrap();

    assert_eq!(
        audio_controller
            .sound2_square_channel_playback_state()
            .length_counter(),
        0
    );
    assert!(
        !audio_controller
            .sound2_square_channel_playback_state()
            .playing()
    );
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0080
    );
}

#[test]
fn audio_mmio_byte_writes_preserve_sound3_write_only_length_and_frequency_fields() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0x0034 as u8)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET + 1, 0x0060 as u8)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0x0056 as u8)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET + 1, 0x00C2 as u8)
        .unwrap();

    let playback_state = audio_controller.wave_channel_playback_state();

    assert_eq!(playback_state.length_counter(), 0x00CC);
    assert_eq!(playback_state.rate(), 0x0256);
    assert!(playback_state.stop_on_length_expiration());
    assert!(playback_state.playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0084
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET))
            .unwrap(),
        0x6000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn disabling_sound3_clears_the_channel_three_status_bit() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0xC000)
        .unwrap();

    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0084
    );

    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0000)
        .unwrap();

    assert!(!audio_controller.wave_channel_playback_state().playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0080
    );
}

#[test]
fn frame_sequencer_length_clock_expires_sound3_and_clears_the_channel_status_bit() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0x00FF)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0xC000)
        .unwrap();

    assert_eq!(audio_controller.wave_channel_playback_state().length_counter(), 1);
    assert!(audio_controller.wave_channel_playback_state().playing());

    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 32_768)
        .unwrap();

    assert_eq!(audio_controller.wave_channel_playback_state().length_counter(), 0);
    assert!(!audio_controller.wave_channel_playback_state().playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0080
    );
}

#[test]
fn sound3_control_x_byte_writes_rearm_wave_runtime_and_apply_the_even_frame_length_quirk() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x00C0)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x0000_00F0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0x20FF)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0xFF)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET + 1, 0x87)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 8)
        .unwrap();

    assert_eq!(audio_controller.wave_channel_output_sample(), 0x0F);
    assert_eq!(audio_controller.wave_channel_playback_state().length_counter(), 1);

    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 32_760)
        .unwrap();
    audio_controller
        .write_mmio_byte(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET + 1, 0x40)
        .unwrap();

    assert_eq!(audio_controller.wave_channel_playback_state().length_counter(), 0);
    assert!(!audio_controller.wave_channel_playback_state().playing());
    assert_eq!(
        audio_controller
            .read_enable_control(&register_bank)
            .unwrap()
            .raw_value(),
        0x0080
    );
}

#[test]
fn advancing_psg_runtime_cycles_waits_for_the_restart_delay_then_latches_the_selected_bank_sample() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x00C0)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x0000_00C0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0x8000)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0x87FF)
        .unwrap();

    let initial_runtime = audio_controller.wave_channel_runtime();

    assert_eq!(audio_controller.wave_channel_output_sample(), 0);
    assert_eq!(initial_runtime.cycles_until_next_sample_advance(), Some(8));
    assert_eq!(initial_runtime.next_sample_index(), 0);

    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 7)
        .unwrap();
    assert_eq!(audio_controller.wave_channel_output_sample(), 0);
    assert_eq!(
        audio_controller
            .wave_channel_runtime()
            .cycles_until_next_sample_advance(),
        Some(1)
    );

    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 1)
        .unwrap();

    assert_eq!(audio_controller.wave_channel_output_sample(), 9);
    assert_eq!(
        audio_controller
            .wave_channel_runtime()
            .cycles_until_next_sample_advance(),
        Some(2)
    );
    assert_eq!(audio_controller.wave_channel_runtime().next_sample_index(), 1);
}

#[test]
fn advancing_psg_runtime_cycles_traverses_both_wave_ram_banks_in_sixty_four_sample_mode() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x00E0)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x0000_0000)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x00A0)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x0000_00D0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0x2000)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0x87FF)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 72)
        .unwrap();

    assert_eq!(audio_controller.wave_channel_output_sample(), 0x0D);
    assert_eq!(audio_controller.wave_channel_runtime().next_sample_index(), 33);
}

#[test]
fn current_mixed_stereo_sample_routes_sound3_through_psg_volume_and_stereo_controls() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, 0x4070)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0x0001)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x00C0)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x0000_00F0)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0x2000)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0x87FF)
        .unwrap();
    audio_controller
        .advance_psg_runtime_cycles(&mut register_bank, 8)
        .unwrap();

    assert_eq!(
        audio_controller
            .current_mixed_stereo_sample(&register_bank)
            .unwrap(),
        GbaAudioStereoSample::new(5_760, 0)
    );
}

#[test]
fn current_mixed_stereo_sample_routes_direct_sound_with_stereo_volume_and_bias() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0x0204)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0000_0080)
        .unwrap();
    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();

    assert_eq!(
        audio_controller
            .current_mixed_stereo_sample(&register_bank)
            .unwrap(),
        GbaAudioStereoSample::new(-24_576, 0)
    );
}

#[test]
fn step_cycles_produces_stereo_samples_at_soundbias_intervals_from_the_current_mix_state() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_direct_sound_control(&mut register_bank, 0x0304)
        .unwrap();
    audio_controller
        .write_bias_control(&mut register_bank, 0x8000)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0000_0020)
        .unwrap();
    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();
    let expected_sample = audio_controller
        .current_mixed_stereo_sample(&register_bank)
        .unwrap();

    let audio_step_outcome = step_audio_cycles(&mut audio_controller, &mut register_bank, 256).unwrap();

    assert_eq!(audio_step_outcome.produced_stereo_samples(), &[expected_sample, expected_sample]);
}

#[test]
fn step_cycles_respects_soundbias_resolution_changes_when_counting_produced_samples() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_direct_sound_control(&mut register_bank, 0x0304)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0000_0020)
        .unwrap();
    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();
    let expected_sample = audio_controller
        .current_mixed_stereo_sample(&register_bank)
        .unwrap();

    audio_controller
        .write_bias_control(&mut register_bank, 0x8000)
        .unwrap();
    let fast_resolution_outcome = step_audio_cycles(&mut audio_controller, &mut register_bank, 256).unwrap();

    audio_controller
        .write_bias_control(&mut register_bank, 0x4000)
        .unwrap();
    let slower_resolution_outcome = step_audio_cycles(&mut audio_controller, &mut register_bank, 256).unwrap();

    assert_eq!(fast_resolution_outcome.produced_stereo_samples(), &[expected_sample, expected_sample]);
    assert_eq!(slower_resolution_outcome.produced_stereo_samples(), &[expected_sample]);
}

#[test]
fn audio_mmio_word_writes_route_fifo_accesses_through_the_audio_controller() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, 0x1122_3344)
        .unwrap();
    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    let audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();
    let channel_a_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(channel_a_summary.sample_count(), 1);
    assert_eq!(channel_a_summary.last_output_sample(), 0x44);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_FIFO_A_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_FIFO_A_HI_OFFSET))
            .unwrap(),
        0x0000
    );
}

#[test]
fn audio_mmio_halfword_writes_route_wave_ram_through_the_sound3_bank_window() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0000)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x3344)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET + 2, 0x1122)
        .unwrap();

    assert_eq!(read_register_word(&register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET), 0x1122_3344);

    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0040)
        .unwrap();

    assert_eq!(read_register_word(&register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET), 0x0000_0000);

    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x7788)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET + 2, 0x5566)
        .unwrap();

    assert_eq!(read_register_word(&register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET), 0x5566_7788);

    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0000)
        .unwrap();

    assert_eq!(read_register_word(&register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET), 0x1122_3344);
}

#[test]
fn disabling_master_audio_reprojects_the_visible_wave_ram_window_to_bank_one() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0000)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x1122_3344)
        .unwrap();
    audio_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0x0040)
        .unwrap();
    audio_controller
        .write_mmio_word(&mut register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0x5566_7788)
        .unwrap();

    assert_eq!(read_register_word(&register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET), 0x5566_7788);

    audio_controller
        .write_enable_control(&mut register_bank, 0x0000)
        .unwrap();

    assert_eq!(read_register_word(&register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET), 0x1122_3344);

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();

    assert_eq!(read_register_word(&register_bank, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET), 0x1122_3344);
}

#[test]
fn samples_channel_a_from_timer_zero_and_requests_dma_refill_once_the_fifo_drops_below_four_words() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0807_0605)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0C0B_0A09)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x100F_0E0D)
        .unwrap();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFE);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    let audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 4).unwrap();
    let continued_audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 2).unwrap();

    let channel_a_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let continued_channel_a_summary = continued_audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(channel_a_summary.sample_count(), 2);
    assert_eq!(channel_a_summary.last_output_sample(), 2);
    assert!(channel_a_summary.dma_refill_requested());
    assert!(audio_step_outcome.any_dma_refill_requested());
    assert_eq!(continued_channel_a_summary.sample_count(), 1);
    assert_eq!(continued_channel_a_summary.last_output_sample(), 3);
}

#[test]
fn records_the_later_timer_overflow_that_first_requests_a_dma_refill() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0807_0605)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0C0B_0A09)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x100F_0E0D)
        .unwrap();

    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFE);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    let audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 5).unwrap();
    let channel_a_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(channel_a_summary.sample_count(), 2);
    assert_eq!(channel_a_summary.last_output_sample(), 2);
    assert!(channel_a_summary.dma_refill_requested());
    assert_eq!(channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(1));
}

#[test]
fn samples_channel_b_from_timer_one_when_soundcnt_hi_selects_timer_one() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    audio_controller
        .write_direct_sound_control(&mut register_bank, 0x4000)
        .unwrap();
    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x847F_027E)
        .unwrap();

    timer_controller.write_reload(GbaTimerId::Timer1, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer1, 0x0080)
        .unwrap();

    let audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();

    let channel_a_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let channel_b_summary = audio_step_outcome.direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(channel_a_summary.sample_count(), 0);
    assert_eq!(channel_b_summary.sample_count(), 1);
    assert_eq!(channel_b_summary.last_output_sample(), 126);
}

#[test]
fn leaves_direct_sound_state_idle_while_master_audio_is_disabled() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut timer_controller = GbaTimerController::new();

    audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)
        .unwrap();
    timer_controller.write_reload(GbaTimerId::Timer0, 0xFFFF);
    timer_controller
        .write_control(&mut register_bank, GbaTimerId::Timer0, 0x0080)
        .unwrap();

    let audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();
    audio_controller
        .write_enable_control(&mut register_bank, 0x0080)
        .unwrap();
    let enabled_audio_step_outcome = sample_timer_overflows(&mut audio_controller, &mut register_bank, &mut timer_controller, 1).unwrap();

    assert_eq!(
        audio_step_outcome
            .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA)
            .sample_count(),
        0
    );
    assert_eq!(
        enabled_audio_step_outcome
            .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA)
            .last_output_sample(),
        1
    );
}

#[test]
fn mirrors_fifo_writes_into_the_mmio_register_window_with_mgba_style_readback() {
    let mut audio_controller = GbaAudioController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let first_readback = audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x1122_3344)
        .unwrap();
    let second_readback = audio_controller
        .write_fifo_word(&mut register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x5566_7788)
        .unwrap();

    assert_eq!(first_readback, 0);
    assert_eq!(second_readback, 0);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_FIFO_A_LO_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))
            .unwrap(),
        0x0000
    );
}

fn sample_timer_overflows(
    audio_controller: &mut GbaAudioController,
    register_bank: &mut GbaIoRegisterBank,
    timer_controller: &mut GbaTimerController,
    elapsed_cycles: u32,
) -> Result<GbaAudioTimerStepOutcome, DolrusError> {
    let (timer_step_chunk, timer_overflow_cycle_count_scratch) = step_timer(timer_controller, register_bank, elapsed_cycles)?;
    let audio_step_chunk = audio_controller.sample_timer_overflow_chunk(register_bank, timer_step_chunk, timer_overflow_cycle_count_scratch.as_slice())?;
    Ok(GbaAudioTimerStepOutcome::from_chunk(audio_step_chunk, &[]))
}

fn step_timer(
    timer_controller: &mut GbaTimerController,
    register_bank: &mut GbaIoRegisterBank,
    elapsed_cycles: u32,
) -> Result<(GbaTimerStepChunk, ScratchVec<u32>), DolrusError> {
    let mut overflow_post_event_cycle_count_scratch = ScratchVec::new();
    let timer_step_chunk = timer_controller.step_into_scratch(register_bank, elapsed_cycles, &mut overflow_post_event_cycle_count_scratch)?;
    Ok((timer_step_chunk, overflow_post_event_cycle_count_scratch))
}

fn step_audio_cycles(
    audio_controller: &mut GbaAudioController,
    register_bank: &mut GbaIoRegisterBank,
    elapsed_cycles: u32,
) -> Result<GbaAudioTimerStepOutcome, DolrusError> {
    let mut produced_stereo_sample_scratch = ScratchVec::new();
    let audio_step_chunk = audio_controller.step_cycles_into_scratch(
        register_bank,
        elapsed_cycles,
        GbaTimerStepChunk::default(),
        &[],
        &mut produced_stereo_sample_scratch,
    )?;
    Ok(GbaAudioTimerStepOutcome::from_chunk(
        audio_step_chunk,
        produced_stereo_sample_scratch.as_slice(),
    ))
}

fn read_register_word(
    register_bank: &GbaIoRegisterBank,
    lower_register_offset: u16,
) -> u32 {
    let lower_halfword = register_bank
        .read_halfword(u32::from(lower_register_offset))
        .unwrap();
    let upper_halfword = register_bank
        .read_halfword(u32::from(lower_register_offset + 2))
        .unwrap();

    u32::from(lower_halfword) | (u32::from(upper_halfword) << 16)
}
