use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferWidth};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, assert_no_pending_dma, configure_dma_registers, read_halfword,
    service_dma_owned_mmio_word_write, write_halfword, write_word,
};

#[test]
fn dma_owned_source_rewrites_do_not_retarget_an_enabled_special_channel_before_activation() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let original_source_address = 0x0200_0200;
    let rewritten_source_address = 0x0200_0220;
    let rewrite_transfer_source_address = 0x0200_0240;
    let destination_address = 0x0300_0200;
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();

    write_halfword(&mut machine, original_source_address, 0x1111);
    write_halfword(&mut machine, rewritten_source_address, 0xAAAA);
    configure_dma_registers(&mut machine, dma_channel_id, original_source_address, destination_address, 1, 0xB000);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(source_lower_register_offset),
        rewritten_source_address,
    );
    assert_no_pending_dma(&machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine
                    .dma_controller
                    .request_special(register_bank, dma_channel_id)?
            );
            Ok(())
        })
        .unwrap();

    let dma1_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma1_transfer_outcome.channel_id(), dma_channel_id);
    assert_eq!(dma1_transfer_outcome.transferred_value(), 0x1111);
    assert_eq!(read_halfword(&machine, destination_address), 0x1111);
    assert_no_pending_dma(&machine);
}

#[test]
fn dma_owned_destination_rewrites_take_effect_after_the_next_repeated_increment_reload_completion() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0300;
    let rewrite_transfer_source_address = 0x0200_0340;
    let original_destination_address = 0x0300_0300;
    let rewritten_destination_address = 0x0300_0400;
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();

    write_halfword(&mut machine, source_address, 0x1111);
    write_halfword(&mut machine, source_address + 2, 0x2222);
    write_halfword(&mut machine, source_address + 4, 0x3333);
    configure_dma_registers(&mut machine, dma_channel_id, source_address, original_destination_address, 1, 0xA260);

    let first_step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(first_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(first_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, original_destination_address), 0x1111);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        rewritten_destination_address,
    );
    assert_no_pending_dma(&machine);

    let second_step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT).unwrap();

    assert_eq!(second_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(second_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, original_destination_address), 0x2222);
    assert_eq!(read_halfword(&machine, rewritten_destination_address), 0);

    let third_step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT).unwrap();

    assert_eq!(third_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(third_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, rewritten_destination_address), 0x3333);
    assert_no_pending_dma(&machine);
}

#[test]
fn dma_owned_special_audio_destination_rewrites_refresh_bindings_without_retargeting_the_latched_fifo_destination() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0400;
    let rewrite_transfer_source_address = 0x0200_0440;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();

    write_word(&mut machine, source_address, 0x1122_3344);
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        channel_b_destination_address,
    );
    assert_no_pending_dma(&machine);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine
                    .dma_controller
                    .request_special(register_bank, dma_channel_id)?
            );
            Ok(())
        })
        .unwrap();

    let dma1_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma1_transfer_outcome.channel_id(), dma_channel_id);
    assert_eq!(dma1_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(dma1_transfer_outcome.transferred_value(), 0x1122_3344);
    assert_no_pending_dma(&machine);
}

#[test]
fn timer_driven_audio_refills_follow_the_rebound_binding_without_retargeting_the_latched_special_fifo_destination() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0500;
    let rewrite_transfer_source_address = 0x0200_0540;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();

    write_word(&mut machine, source_address, 0x1122_3344);
    write_word(&mut machine, source_address + 4, 0x5566_7788);
    write_word(&mut machine, source_address + 8, 0x99AA_BBCC);
    write_word(&mut machine, source_address + 12, 0xDDEE_FF00);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        channel_b_destination_address,
    );
    assert_no_pending_dma(&machine);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));

    let refill_request_outcome = machine.step(1).unwrap();
    let refill_request_channel_a_summary = refill_request_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let refill_request_channel_b_summary = refill_request_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(refill_request_channel_a_summary.sample_count(), 1);
    assert_eq!(refill_request_channel_a_summary.last_output_sample(), 0);
    assert!(refill_request_channel_a_summary.dma_refill_requested());
    assert_eq!(refill_request_channel_b_summary.sample_count(), 1);
    assert_eq!(refill_request_channel_b_summary.last_output_sample(), 1);
    assert!(refill_request_channel_b_summary.dma_refill_requested());
    assert_eq!(refill_request_outcome.special_dma_activation_count(), 1);
    assert_eq!(refill_request_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);

    let continued_audio_step_outcome = machine.step(4).unwrap();
    let continued_channel_a_summary = continued_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let continued_channel_b_summary = continued_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(continued_channel_a_summary.sample_count(), 4);
    assert_eq!(continued_channel_a_summary.last_output_sample(), 0x11);
    assert_eq!(continued_channel_b_summary.sample_count(), 4);
    assert_eq!(continued_channel_b_summary.last_output_sample(), 0);
    assert!(continued_channel_b_summary.dma_refill_requested());
    assert_eq!(continued_audio_step_outcome.special_dma_activation_count(), 1);
    assert_eq!(continued_audio_step_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);
}

#[test]
fn timer_driven_audio_refills_target_the_rewritten_fifo_after_a_special_channel_re_latch() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0600;
    let rewrite_transfer_source_address = 0x0200_0640;
    let disable_transfer_source_address = 0x0200_0680;
    let enable_transfer_source_address = 0x0200_06C0;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();

    write_word(&mut machine, source_address, 0x1122_3344);
    write_word(&mut machine, source_address + 4, 0x5566_7788);
    write_word(&mut machine, source_address + 8, 0x99AA_BBCC);
    write_word(&mut machine, source_address + 12, 0xDDEE_FF00);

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
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x1413_1211)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        channel_b_destination_address,
    );
    assert_no_pending_dma(&machine);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));

    service_dma_owned_mmio_word_write(&mut machine, disable_transfer_source_address, dma_count_and_control_address, 0x3640_0001);
    assert_no_pending_dma(&machine);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_word_write(&mut machine, enable_transfer_source_address, dma_count_and_control_address, 0xB640_0001);
    assert_no_pending_dma(&machine);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));

    let refill_request_outcome = machine.step(1).unwrap();
    let refill_request_channel_a_summary = refill_request_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let refill_request_channel_b_summary = refill_request_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(refill_request_channel_a_summary.sample_count(), 1);
    assert_eq!(refill_request_channel_a_summary.last_output_sample(), 1);
    assert!(refill_request_channel_a_summary.dma_refill_requested());
    assert_eq!(refill_request_channel_b_summary.sample_count(), 1);
    assert_eq!(refill_request_channel_b_summary.last_output_sample(), 0x11);
    assert!(refill_request_channel_b_summary.dma_refill_requested());
    assert_eq!(refill_request_outcome.special_dma_activation_count(), 1);
    assert_eq!(refill_request_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);

    let continued_audio_step_outcome = machine.step(4).unwrap();
    let continued_channel_a_summary = continued_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let continued_channel_b_summary = continued_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(continued_channel_a_summary.sample_count(), 4);
    assert_eq!(continued_channel_a_summary.last_output_sample(), 0);
    assert!(continued_channel_a_summary.dma_refill_requested());
    assert_eq!(continued_channel_b_summary.sample_count(), 4);
    assert_eq!(continued_channel_b_summary.last_output_sample(), 0x44);
    assert!(!continued_channel_b_summary.dma_refill_requested());
    assert_eq!(continued_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(continued_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn mixed_dual_channel_destination_rewrites_preserve_independent_live_targets_and_source_latch_state_across_divergent_rebind_paths() {
    let mut machine = GbaMachine::new().unwrap();
    let channel_a_dma_channel_id = GbaDmaChannelId::Dma1;
    let channel_b_dma_channel_id = GbaDmaChannelId::Dma2;
    let channel_a_original_source_address = 0x0200_1B00;
    let channel_a_rewritten_source_address = 0x0200_1B40;
    let channel_b_original_source_address = 0x0200_1B80;
    let channel_b_rewritten_source_address = 0x0200_1BC0;
    let channel_a_source_rewrite_transfer_source_address = 0x0200_1C00;
    let channel_b_source_rewrite_transfer_source_address = 0x0200_1C40;
    let channel_a_destination_rewrite_transfer_source_address = 0x0200_1C80;
    let channel_b_destination_rewrite_transfer_source_address = 0x0200_1CC0;
    let channel_a_rewrite_to_non_special_transfer_source_address = 0x0200_1D00;
    let channel_b_rewrite_to_non_special_transfer_source_address = 0x0200_1D40;
    let channel_a_restore_special_transfer_source_address = 0x0200_1D80;
    let channel_b_disable_transfer_source_address = 0x0200_1DC0;
    let channel_b_restore_special_transfer_source_address = 0x0200_1E00;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let channel_a_source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.source_register_offsets().0);
    let channel_b_source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.source_register_offsets().0);
    let channel_a_destination_register_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.destination_register_offsets().0);
    let channel_b_destination_register_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.destination_register_offsets().0);
    let channel_a_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset());
    let channel_b_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset());

    let channel_a_original_words = [
        0x0403_0201,
        0x0807_0605,
        0x0C0B_0A09,
        0x100F_0E0D,
        0x1413_1211,
        0x1817_1615,
        0x1C1B_1A19,
        0x201F_1E1D,
    ];
    let channel_a_rewritten_words = [0xA4A3_A2A1, 0xA8A7_A6A5, 0xACAB_AAA9, 0xB0AF_AEAD];
    let channel_b_original_words = [
        0x4443_4241,
        0x4847_4645,
        0x4C4B_4A49,
        0x504F_4E4D,
        0x5453_5251,
        0x5857_5655,
        0x5C5B_5A59,
        0x605F_5E5D,
    ];
    let channel_b_rewritten_words = [0xC4C3_C2C1, 0xC8C7_C6C5, 0xCCCB_CAC9, 0xD0CF_CECD];

    for (word_index, word_value) in channel_a_original_words.into_iter().enumerate() {
        write_word(&mut machine, channel_a_original_source_address + (word_index as u32 * 4), word_value);
    }
    for (word_index, word_value) in channel_a_rewritten_words.into_iter().enumerate() {
        write_word(&mut machine, channel_a_rewritten_source_address + (word_index as u32 * 4), word_value);
    }
    for (word_index, word_value) in channel_b_original_words.into_iter().enumerate() {
        write_word(&mut machine, channel_b_original_source_address + (word_index as u32 * 4), word_value);
    }
    for (word_index, word_value) in channel_b_rewritten_words.into_iter().enumerate() {
        write_word(&mut machine, channel_b_rewritten_source_address + (word_index as u32 * 4), word_value);
    }

    configure_dma_registers(
        &mut machine,
        channel_a_dma_channel_id,
        channel_a_original_source_address,
        channel_a_destination_address,
        1,
        0xB640,
    );
    configure_dma_registers(
        &mut machine,
        channel_b_dma_channel_id,
        channel_b_original_source_address,
        channel_b_destination_address,
        1,
        0xB640,
    );

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine.dma_controller.request_special_with_options(
                    register_bank,
                    channel_a_dma_channel_id,
                    GbaDmaActivationOptions::new()
                        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                        .with_transfer_unit_count_override(4)
                        .with_transfer_width_override(GbaDmaTransferWidth::Word),
                )?
            );
            assert!(
                machine.dma_controller.request_special_with_options(
                    register_bank,
                    channel_b_dma_channel_id,
                    GbaDmaActivationOptions::new()
                        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                        .with_transfer_unit_count_override(4)
                        .with_transfer_width_override(GbaDmaTransferWidth::Word),
                )?
            );
            Ok(())
        })
        .unwrap();

    for _transfer_index in 0..8 {
        machine.service_next_dma_transfer().unwrap().unwrap();
    }
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_source_rewrite_transfer_source_address,
        channel_a_source_register_address,
        channel_a_rewritten_source_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_source_rewrite_transfer_source_address,
        channel_b_source_register_address,
        channel_b_rewritten_source_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_destination_rewrite_transfer_source_address,
        channel_a_destination_register_address,
        channel_b_destination_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_destination_rewrite_transfer_source_address,
        channel_b_destination_register_address,
        channel_a_destination_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_rewrite_to_non_special_transfer_source_address,
        channel_a_count_and_control_address,
        0xA640_0002,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_rewrite_to_non_special_transfer_source_address,
        channel_b_count_and_control_address,
        0xA640_0002,
    );

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_restore_special_transfer_source_address,
        channel_a_count_and_control_address,
        0xB200_0002,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_disable_transfer_source_address,
        channel_b_count_and_control_address,
        0x2640_0002,
    );

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_restore_special_transfer_source_address,
        channel_b_count_and_control_address,
        0xB200_0002,
    );

    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_b_dma_channel_id)
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine.dma_controller.request_special_with_options(
                    register_bank,
                    channel_a_dma_channel_id,
                    GbaDmaActivationOptions::new()
                        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                        .with_transfer_unit_count_override(4)
                        .with_transfer_width_override(GbaDmaTransferWidth::Word),
                )?
            );
            assert!(
                machine.dma_controller.request_special_with_options(
                    register_bank,
                    channel_b_dma_channel_id,
                    GbaDmaActivationOptions::new()
                        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                        .with_transfer_unit_count_override(4)
                        .with_transfer_width_override(GbaDmaTransferWidth::Word),
                )?
            );
            Ok(())
        })
        .unwrap();

    let first_channel_a_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_channel_a_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let third_channel_a_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_channel_a_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let first_channel_b_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_channel_b_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let third_channel_b_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_channel_b_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_channel_a_transfer_outcome.channel_id(), channel_a_dma_channel_id);
    assert_eq!(first_channel_a_transfer_outcome.source_address(), channel_a_original_source_address + 16);
    assert_eq!(first_channel_a_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_channel_a_transfer_outcome.transferred_value(), 0x1413_1211);
    assert_eq!(second_channel_a_transfer_outcome.source_address(), channel_a_original_source_address + 20);
    assert_eq!(second_channel_a_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(third_channel_a_transfer_outcome.source_address(), channel_a_original_source_address + 24);
    assert_eq!(third_channel_a_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_channel_a_transfer_outcome.source_address(), channel_a_original_source_address + 28);
    assert_eq!(fourth_channel_a_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_channel_a_transfer_outcome.transferred_value(), 0x201F_1E1D);

    assert_eq!(first_channel_b_transfer_outcome.channel_id(), channel_b_dma_channel_id);
    assert_eq!(first_channel_b_transfer_outcome.source_address(), channel_b_rewritten_source_address);
    assert_eq!(first_channel_b_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_channel_b_transfer_outcome.transferred_value(), 0xC4C3_C2C1);
    assert_eq!(second_channel_b_transfer_outcome.source_address(), channel_b_rewritten_source_address + 4);
    assert_eq!(second_channel_b_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(third_channel_b_transfer_outcome.source_address(), channel_b_rewritten_source_address + 8);
    assert_eq!(third_channel_b_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_channel_b_transfer_outcome.source_address(), channel_b_rewritten_source_address + 12);
    assert_eq!(fourth_channel_b_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_channel_b_transfer_outcome.transferred_value(), 0xD0CF_CECD);
    assert_no_pending_dma(&machine);
}

#[test]
fn mixed_dual_channel_timer_driven_refills_send_both_rebound_bursts_into_fifo_a_when_swapped_destinations_and_divergent_relatch_paths_preserve_live_targets() {
    let mut machine = GbaMachine::new().unwrap();
    let channel_a_dma_channel_id = GbaDmaChannelId::Dma1;
    let channel_b_dma_channel_id = GbaDmaChannelId::Dma2;
    let channel_a_original_source_address = 0x0200_1E40;
    let channel_a_rewritten_source_address = 0x0200_1E80;
    let channel_b_original_source_address = 0x0200_1EC0;
    let channel_b_rewritten_source_address = 0x0200_1F00;
    let channel_a_source_rewrite_transfer_source_address = 0x0200_1F40;
    let channel_b_source_rewrite_transfer_source_address = 0x0200_1F80;
    let channel_a_destination_rewrite_transfer_source_address = 0x0200_1FC0;
    let channel_b_destination_rewrite_transfer_source_address = 0x0200_2000;
    let channel_a_rewrite_to_non_special_transfer_source_address = 0x0200_2040;
    let channel_b_rewrite_to_non_special_transfer_source_address = 0x0200_2080;
    let channel_a_restore_special_transfer_source_address = 0x0200_20C0;
    let channel_b_disable_transfer_source_address = 0x0200_2100;
    let channel_b_restore_special_transfer_source_address = 0x0200_2140;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let channel_a_source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.source_register_offsets().0);
    let channel_b_source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.source_register_offsets().0);
    let channel_a_destination_register_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.destination_register_offsets().0);
    let channel_b_destination_register_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.destination_register_offsets().0);
    let channel_a_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset());
    let channel_b_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset());

    let channel_a_original_words = [
        0x0403_0201,
        0x0807_0605,
        0x0C0B_0A09,
        0x100F_0E0D,
        0x1413_1211,
        0x1817_1615,
        0x1C1B_1A19,
        0x201F_1E1D,
    ];
    let channel_a_rewritten_words = [0xA4A3_A2A1, 0xA8A7_A6A5, 0xACAB_AAA9, 0xB0AF_AEAD];
    let channel_b_original_words = [
        0x4443_4241,
        0x4847_4645,
        0x4C4B_4A49,
        0x504F_4E4D,
        0x5453_5251,
        0x5857_5655,
        0x5C5B_5A59,
        0x605F_5E5D,
    ];
    let channel_b_rewritten_words = [0xC4C3_C2C1, 0xC8C7_C6C5, 0xCCCB_CAC9, 0xD0CF_CECD];

    for (word_index, word_value) in channel_a_original_words.into_iter().enumerate() {
        write_word(&mut machine, channel_a_original_source_address + (word_index as u32 * 4), word_value);
    }
    for (word_index, word_value) in channel_a_rewritten_words.into_iter().enumerate() {
        write_word(&mut machine, channel_a_rewritten_source_address + (word_index as u32 * 4), word_value);
    }
    for (word_index, word_value) in channel_b_original_words.into_iter().enumerate() {
        write_word(&mut machine, channel_b_original_source_address + (word_index as u32 * 4), word_value);
    }
    for (word_index, word_value) in channel_b_rewritten_words.into_iter().enumerate() {
        write_word(&mut machine, channel_b_rewritten_source_address + (word_index as u32 * 4), word_value);
    }

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_direct_sound_control(register_bank, 0x4000)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x6463_6261)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0xE4E3_E2E1)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x0080)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(
        &mut machine,
        channel_a_dma_channel_id,
        channel_a_original_source_address,
        channel_a_destination_address,
        1,
        0xB640,
    );
    configure_dma_registers(
        &mut machine,
        channel_b_dma_channel_id,
        channel_b_original_source_address,
        channel_b_destination_address,
        1,
        0xB640,
    );

    let first_refill_outcome = machine.step(1).unwrap();
    let first_refill_channel_a_summary = first_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let first_refill_channel_b_summary = first_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(first_refill_channel_a_summary.sample_count(), 1);
    assert_eq!(first_refill_channel_a_summary.last_output_sample(), 0x61);
    assert_eq!(first_refill_channel_b_summary.sample_count(), 1);
    assert_eq!(first_refill_channel_b_summary.last_output_sample(), 0xE1u8 as i8);
    assert_eq!(first_refill_outcome.special_dma_activation_count(), 2);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 8);
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_b_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_source_rewrite_transfer_source_address,
        channel_a_source_register_address,
        channel_a_rewritten_source_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_source_rewrite_transfer_source_address,
        channel_b_source_register_address,
        channel_b_rewritten_source_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_destination_rewrite_transfer_source_address,
        channel_a_destination_register_address,
        channel_b_destination_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_destination_rewrite_transfer_source_address,
        channel_b_destination_register_address,
        channel_a_destination_address,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_rewrite_to_non_special_transfer_source_address,
        channel_a_count_and_control_address,
        0xA640_0002,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_rewrite_to_non_special_transfer_source_address,
        channel_b_count_and_control_address,
        0xA640_0002,
    );

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_a_restore_special_transfer_source_address,
        channel_a_count_and_control_address,
        0xB200_0002,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_disable_transfer_source_address,
        channel_b_count_and_control_address,
        0x2640_0002,
    );

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_restore_special_transfer_source_address,
        channel_b_count_and_control_address,
        0xB200_0002,
    );

    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_b_dma_channel_id)
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

    let resumed_refill_outcome = machine.step(8).unwrap();
    let resumed_refill_channel_a_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let resumed_refill_channel_b_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(resumed_refill_channel_a_summary.sample_count(), 8);
    assert_eq!(resumed_refill_channel_a_summary.last_output_sample(), 0x05);
    assert_eq!(resumed_refill_channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(3));
    assert!(resumed_refill_channel_a_summary.dma_refill_requested());
    assert_eq!(resumed_refill_channel_b_summary.sample_count(), 8);
    assert_eq!(resumed_refill_channel_b_summary.last_output_sample(), 0x45);
    assert_eq!(resumed_refill_channel_b_summary.first_dma_refill_post_trigger_cycle_count(), Some(3));
    assert!(resumed_refill_channel_b_summary.dma_refill_requested());
    assert!(
        resumed_refill_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(resumed_refill_outcome.special_dma_activation_count(), 2);
    assert_eq!(resumed_refill_outcome.serviced_dma_transfer_count(), 8);
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_b_dma_channel_id)
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

    let post_resume_audio_step_outcome = machine.step(8).unwrap();
    let post_resume_channel_a_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let post_resume_channel_b_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(post_resume_channel_a_summary.sample_count(), 8);
    assert_eq!(post_resume_channel_a_summary.last_output_sample(), 0xCDu8 as i8);
    assert_eq!(post_resume_channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(7));
    assert!(post_resume_channel_a_summary.dma_refill_requested());
    assert_eq!(post_resume_channel_b_summary.sample_count(), 8);
    assert_eq!(post_resume_channel_b_summary.last_output_sample(), 0x4D);
    assert_eq!(post_resume_channel_b_summary.first_dma_refill_post_trigger_cycle_count(), Some(7));
    assert!(post_resume_channel_b_summary.dma_refill_requested());
    assert!(
        post_resume_audio_step_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 2);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 8);
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_b_dma_channel_id)
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&machine);
}
