use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_timers::GbaTimerId;

use super::super::super::GbaMachine;
use super::super::machine_test_support::{
    GBA_IO_START_ADDRESS, assert_no_pending_dma, configure_dma_registers, service_dma_owned_mmio_halfword_write, service_dma_owned_mmio_word_write,
    write_halfword, write_word,
};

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
fn dma_owned_special_audio_destination_lower_halfword_rewrites_refresh_bindings_without_retargeting_the_latched_fifo_destination() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_1400;
    let rewrite_transfer_source_address = 0x0200_1440;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();

    write_word(&mut machine, source_address, 0x1122_3344);
    write_halfword(&mut machine, rewrite_transfer_source_address, channel_b_destination_address as u16);
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        channel_b_destination_address as u16,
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
fn timer_driven_audio_refills_follow_the_rebound_binding_after_a_destination_lower_halfword_rewrite_without_retargeting_the_latched_special_fifo_destination() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_1500;
    let rewrite_transfer_source_address = 0x0200_1540;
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
    write_halfword(&mut machine, rewrite_transfer_source_address, channel_b_destination_address as u16);
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        channel_b_destination_address as u16,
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
fn timer_driven_audio_refills_target_the_rewritten_fifo_after_halfword_destination_and_control_rewrites_force_a_special_channel_re_latch() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_1600;
    let rewrite_transfer_source_address = 0x0200_1640;
    let disable_transfer_source_address = 0x0200_1680;
    let enable_transfer_source_address = 0x0200_16C0;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let control_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.control_register_offset());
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
    write_halfword(&mut machine, rewrite_transfer_source_address, channel_b_destination_address as u16);
    write_halfword(&mut machine, disable_transfer_source_address, 0x3640);
    write_halfword(&mut machine, enable_transfer_source_address, 0xB640);
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        channel_b_destination_address as u16,
    );
    assert_no_pending_dma(&machine);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));

    service_dma_owned_mmio_halfword_write(&mut machine, disable_transfer_source_address, control_register_address, 0x3640);
    assert_no_pending_dma(&machine);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_halfword_write(&mut machine, enable_transfer_source_address, control_register_address, 0xB640);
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
