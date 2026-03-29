use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferWidth};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, assert_no_pending_dma, configure_dma_registers, read_io_halfword, service_dma_owned_mmio_halfword_write,
    service_dma_owned_mmio_word_write, write_word,
};

#[test]
fn special_audio_channels_restart_from_the_programmed_source_after_disable_and_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0700;
    let disable_transfer_source_address = 0x0200_0740;
    let enable_transfer_source_address = 0x0200_0780;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x4443_4241);
    write_word(&mut machine, source_address + 20, 0x4847_4645);
    write_word(&mut machine, source_address + 24, 0x4C4B_4A49);
    write_word(&mut machine, source_address + 28, 0x504F_4E4D);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x6463_6261)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

    let first_refill_outcome = machine.step(1).unwrap();

    assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(&mut machine, disable_transfer_source_address, dma_count_and_control_address, 0x3640_0001);
    service_dma_owned_mmio_word_write(&mut machine, enable_transfer_source_address, dma_count_and_control_address, 0xB640_0001);
    assert_no_pending_dma(&machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine.dma_controller.request_special_with_options(
                    register_bank,
                    dma_channel_id,
                    GbaDmaActivationOptions::new()
                        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                        .with_transfer_unit_count_override(4)
                        .with_transfer_width_override(GbaDmaTransferWidth::Word),
                )?
            );
            Ok(())
        })
        .unwrap();

    let first_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let third_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_relatched_transfer_outcome.source_address(), source_address);
    assert_eq!(first_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_relatched_transfer_outcome.transferred_value(), 0x0403_0201);
    assert_eq!(second_relatched_transfer_outcome.source_address(), source_address + 4);
    assert_eq!(third_relatched_transfer_outcome.source_address(), source_address + 8);
    assert_eq!(fourth_relatched_transfer_outcome.source_address(), source_address + 12);
    assert_eq!(fourth_relatched_transfer_outcome.transferred_value(), 0x100F_0E0D);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_keep_the_latched_source_cursor_after_a_dma_owned_source_rewrite_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let original_source_address = 0x0200_0800;
    let rewritten_source_address = 0x0200_0840;
    let rewrite_transfer_source_address = 0x0200_0880;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();

    write_word(&mut machine, original_source_address, 0x0403_0201);
    write_word(&mut machine, original_source_address + 4, 0x0807_0605);
    write_word(&mut machine, original_source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, original_source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, original_source_address + 16, 0x1413_1211);
    write_word(&mut machine, original_source_address + 20, 0x1817_1615);
    write_word(&mut machine, original_source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, original_source_address + 28, 0x201F_1E1D);
    write_word(&mut machine, rewritten_source_address, 0xA4A3_A2A1);
    write_word(&mut machine, rewritten_source_address + 4, 0xA8A7_A6A5);
    write_word(&mut machine, rewritten_source_address + 8, 0xACAB_AAA9);
    write_word(&mut machine, rewritten_source_address + 12, 0xB0AF_AEAD);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x6463_6261)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, original_source_address, channel_a_destination_address, 1, 0xB640);

    let first_refill_outcome = machine.step(1).unwrap();

    assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);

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
                machine.dma_controller.request_special_with_options(
                    register_bank,
                    dma_channel_id,
                    GbaDmaActivationOptions::new()
                        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                        .with_transfer_unit_count_override(4)
                        .with_transfer_width_override(GbaDmaTransferWidth::Word),
                )?
            );
            Ok(())
        })
        .unwrap();

    let first_continued_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_continued_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let third_continued_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_continued_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_continued_transfer_outcome.source_address(), original_source_address + 16);
    assert_eq!(first_continued_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_continued_transfer_outcome.transferred_value(), 0x1413_1211);
    assert_eq!(second_continued_transfer_outcome.source_address(), original_source_address + 20);
    assert_eq!(third_continued_transfer_outcome.source_address(), original_source_address + 24);
    assert_eq!(fourth_continued_transfer_outcome.source_address(), original_source_address + 28);
    assert_eq!(fourth_continued_transfer_outcome.transferred_value(), 0x201F_1E1D);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_restart_from_the_rewritten_source_after_a_dma_owned_source_rewrite_and_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let original_source_address = 0x0200_0900;
    let rewritten_source_address = 0x0200_0940;
    let rewrite_transfer_source_address = 0x0200_0980;
    let disable_transfer_source_address = 0x0200_09C0;
    let enable_transfer_source_address = 0x0200_0A00;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();

    write_word(&mut machine, original_source_address, 0x0403_0201);
    write_word(&mut machine, original_source_address + 4, 0x0807_0605);
    write_word(&mut machine, original_source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, original_source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, original_source_address + 16, 0x1413_1211);
    write_word(&mut machine, original_source_address + 20, 0x1817_1615);
    write_word(&mut machine, original_source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, original_source_address + 28, 0x201F_1E1D);
    write_word(&mut machine, rewritten_source_address, 0xA4A3_A2A1);
    write_word(&mut machine, rewritten_source_address + 4, 0xA8A7_A6A5);
    write_word(&mut machine, rewritten_source_address + 8, 0xACAB_AAA9);
    write_word(&mut machine, rewritten_source_address + 12, 0xB0AF_AEAD);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x6463_6261)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, original_source_address, channel_a_destination_address, 1, 0xB640);

    let first_refill_outcome = machine.step(1).unwrap();

    assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(source_lower_register_offset),
        rewritten_source_address,
    );
    service_dma_owned_mmio_word_write(&mut machine, disable_transfer_source_address, dma_count_and_control_address, 0x3640_0001);
    service_dma_owned_mmio_word_write(&mut machine, enable_transfer_source_address, dma_count_and_control_address, 0xB640_0001);
    assert_no_pending_dma(&machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine.dma_controller.request_special_with_options(
                    register_bank,
                    dma_channel_id,
                    GbaDmaActivationOptions::new()
                        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                        .with_transfer_unit_count_override(4)
                        .with_transfer_width_override(GbaDmaTransferWidth::Word),
                )?
            );
            Ok(())
        })
        .unwrap();

    let first_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let third_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_relatched_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_relatched_transfer_outcome.source_address(), rewritten_source_address);
    assert_eq!(first_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_relatched_transfer_outcome.transferred_value(), 0xA4A3_A2A1);
    assert_eq!(second_relatched_transfer_outcome.source_address(), rewritten_source_address + 4);
    assert_eq!(third_relatched_transfer_outcome.source_address(), rewritten_source_address + 8);
    assert_eq!(fourth_relatched_transfer_outcome.source_address(), rewritten_source_address + 12);
    assert_eq!(fourth_relatched_transfer_outcome.transferred_value(), 0xB0AF_AEAD);
    assert_no_pending_dma(&machine);
}

#[test]
fn mixed_dual_channel_refills_resume_with_independent_source_latch_state_when_dma_owned_source_rewrites_and_special_timing_restores_happen_before_one_machine_step()
 {
    let mut machine = GbaMachine::new().unwrap();
    let channel_a_dma_channel_id = GbaDmaChannelId::Dma1;
    let channel_b_dma_channel_id = GbaDmaChannelId::Dma2;
    let channel_a_original_source_address = 0x0200_1800;
    let channel_a_rewritten_source_address = 0x0200_1840;
    let channel_b_original_source_address = 0x0200_1880;
    let channel_b_rewritten_source_address = 0x0200_18C0;
    let channel_a_source_rewrite_transfer_source_address = 0x0200_1900;
    let channel_b_source_rewrite_transfer_source_address = 0x0200_1940;
    let channel_a_rewrite_to_non_special_transfer_source_address = 0x0200_1980;
    let channel_b_rewrite_to_non_special_transfer_source_address = 0x0200_19C0;
    let channel_a_rewrite_to_special_transfer_source_address = 0x0200_1A00;
    let channel_b_disable_transfer_source_address = 0x0200_1A40;
    let channel_b_restore_special_transfer_source_address = 0x0200_1A80;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let channel_a_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset());
    let channel_b_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset());
    let channel_a_source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.source_register_offsets().0);
    let channel_b_source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.source_register_offsets().0);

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
    let channel_b_rewritten_words = [0xC4C3_C2C1, 0xC8C7_C6C5, 0xCCCBCAC9, 0xD0CF_CECD];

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
        channel_a_rewrite_to_special_transfer_source_address,
        channel_a_count_and_control_address,
        0xB200_0002,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_disable_transfer_source_address,
        channel_b_count_and_control_address,
        0x2640_0002,
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        channel_b_restore_special_transfer_source_address,
        channel_b_count_and_control_address,
        0xB200_0002,
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_b_dma_channel_id)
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
        Some(channel_a_dma_channel_id)
    );
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_b_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

    let post_resume_audio_step_outcome = machine.step(12).unwrap();
    let post_resume_channel_a_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let post_resume_channel_b_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(post_resume_channel_a_summary.sample_count(), 12);
    assert_eq!(post_resume_channel_a_summary.last_output_sample(), 0x11);
    assert!(!post_resume_channel_a_summary.dma_refill_requested());
    assert_eq!(post_resume_channel_b_summary.sample_count(), 12);
    assert_eq!(post_resume_channel_b_summary.last_output_sample(), 0xC1u8 as i8);
    assert!(!post_resume_channel_b_summary.dma_refill_requested());
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn timer_driven_refills_resume_with_the_existing_source_latch_when_dma_owned_halfword_source_and_control_rewrites_restore_special_timing_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let original_source_address = 0x0200_1B00;
    let rewritten_source_address = 0x0200_1B40;
    let source_rewrite_transfer_source_address = 0x0200_1B80;
    let rewrite_to_non_special_count_source_address = 0x0200_1BC0;
    let rewrite_to_non_special_control_source_address = 0x0200_1C00;
    let restore_special_count_source_address = 0x0200_1C40;
    let restore_special_control_source_address = 0x0200_1C80;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let restored_special_control_value = 0xB200u16;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let source_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.source_register_offsets().0);
    let count_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());
    let control_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.control_register_offset());

    write_word(&mut machine, original_source_address, 0x0403_0201);
    write_word(&mut machine, original_source_address + 4, 0x0807_0605);
    write_word(&mut machine, original_source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, original_source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, original_source_address + 16, 0x1413_1211);
    write_word(&mut machine, original_source_address + 20, 0x1817_1615);
    write_word(&mut machine, original_source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, original_source_address + 28, 0x201F_1E1D);
    write_word(&mut machine, rewritten_source_address, 0xA4A3_A2A1);
    write_word(&mut machine, rewritten_source_address + 4, 0xA8A7_A6A5);
    write_word(&mut machine, rewritten_source_address + 8, 0xACAB_AAA9);
    write_word(&mut machine, rewritten_source_address + 12, 0xB0AF_AEAD);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x6463_6261)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, original_source_address, channel_a_destination_address, 1, 0xB640);

    let first_refill_outcome = machine.step(1).unwrap();

    assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        source_rewrite_transfer_source_address,
        source_register_address,
        rewritten_source_address as u16,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.source_register_offsets().0),
        rewritten_source_address as u16
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_to_non_special_count_source_address,
        count_register_address,
        rewritten_transfer_unit_count,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), 0xB640);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_to_non_special_control_source_address,
        control_register_address,
        non_special_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        restore_special_count_source_address,
        count_register_address,
        rewritten_transfer_unit_count,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        restore_special_control_source_address,
        control_register_address,
        restored_special_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.control_register_offset()),
        restored_special_control_value
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    let resumed_refill_outcome = machine.step(8).unwrap();
    let resumed_refill_channel_a_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(resumed_refill_channel_a_summary.sample_count(), 8);
    assert_eq!(resumed_refill_channel_a_summary.last_output_sample(), 0x05);
    assert_eq!(resumed_refill_channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(3));
    assert!(resumed_refill_channel_a_summary.dma_refill_requested());
    assert!(
        resumed_refill_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(resumed_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(resumed_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    let post_resume_audio_step_outcome = machine.step(12).unwrap();
    let post_resume_channel_a_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(post_resume_channel_a_summary.sample_count(), 12);
    assert_eq!(post_resume_channel_a_summary.last_output_sample(), 0x11);
    assert!(!post_resume_channel_a_summary.dma_refill_requested());
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn timer_driven_refills_resume_from_the_rewritten_source_when_dma_owned_halfword_source_and_control_rewrites_restore_special_timing_after_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let original_source_address = 0x0200_1D00;
    let rewritten_source_address = 0x0200_1D40;
    let source_rewrite_transfer_source_address = 0x0200_1D80;
    let rewrite_to_non_special_count_source_address = 0x0200_1DC0;
    let rewrite_to_non_special_control_source_address = 0x0200_1E00;
    let disable_transfer_source_address = 0x0200_1E40;
    let restore_special_count_source_address = 0x0200_1E80;
    let restore_special_control_source_address = 0x0200_1EC0;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let disabled_non_special_control_value = 0x2640u16;
    let restored_special_control_value = 0xB200u16;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let source_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.source_register_offsets().0);
    let count_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());
    let control_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.control_register_offset());

    write_word(&mut machine, original_source_address, 0x0403_0201);
    write_word(&mut machine, original_source_address + 4, 0x0807_0605);
    write_word(&mut machine, original_source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, original_source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, original_source_address + 16, 0x1413_1211);
    write_word(&mut machine, original_source_address + 20, 0x1817_1615);
    write_word(&mut machine, original_source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, original_source_address + 28, 0x201F_1E1D);
    write_word(&mut machine, rewritten_source_address, 0xA4A3_A2A1);
    write_word(&mut machine, rewritten_source_address + 4, 0xA8A7_A6A5);
    write_word(&mut machine, rewritten_source_address + 8, 0xACAB_AAA9);
    write_word(&mut machine, rewritten_source_address + 12, 0xB0AF_AEAD);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x6463_6261)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, original_source_address, channel_a_destination_address, 1, 0xB640);

    let first_refill_outcome = machine.step(1).unwrap();

    assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        source_rewrite_transfer_source_address,
        source_register_address,
        rewritten_source_address as u16,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.source_register_offsets().0),
        rewritten_source_address as u16
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_to_non_special_count_source_address,
        count_register_address,
        rewritten_transfer_unit_count,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), 0xB640);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_to_non_special_control_source_address,
        control_register_address,
        non_special_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        disable_transfer_source_address,
        control_register_address,
        disabled_non_special_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.control_register_offset()),
        disabled_non_special_control_value
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        restore_special_count_source_address,
        count_register_address,
        rewritten_transfer_unit_count,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.control_register_offset()),
        disabled_non_special_control_value
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        restore_special_control_source_address,
        control_register_address,
        restored_special_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.control_register_offset()),
        restored_special_control_value
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    let resumed_refill_outcome = machine.step(8).unwrap();
    let resumed_refill_channel_a_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(resumed_refill_channel_a_summary.sample_count(), 8);
    assert_eq!(resumed_refill_channel_a_summary.last_output_sample(), 0x05);
    assert_eq!(resumed_refill_channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(3));
    assert!(resumed_refill_channel_a_summary.dma_refill_requested());
    assert!(
        resumed_refill_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(resumed_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(resumed_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    let post_resume_audio_step_outcome = machine.step(12).unwrap();
    let post_resume_channel_a_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(post_resume_channel_a_summary.sample_count(), 12);
    assert_eq!(post_resume_channel_a_summary.last_output_sample(), 0xA1u8 as i8);
    assert!(!post_resume_channel_a_summary.dma_refill_requested());
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}
