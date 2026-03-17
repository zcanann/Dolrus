use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{
    GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, assert_no_pending_dma, configure_dma_channel, configure_dma_registers, read_halfword,
    write_halfword, write_word,
};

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
