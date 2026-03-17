use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferWidth};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, assert_no_pending_dma, configure_dma_registers, read_io_halfword, service_dma_owned_mmio_word_write, write_word,
};

#[test]
fn special_audio_channels_ignore_dma_owned_count_and_control_rewrites_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0C00;
    let rewrite_transfer_source_address = 0x0200_0C40;
    let rewritten_transfer_unit_count = 2u16;
    let rewritten_control_value = 0xB200u16;
    let rewritten_count_and_control_value = 0xB200_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        dma_count_and_control_address,
        rewritten_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), rewritten_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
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

    assert_eq!(first_continued_transfer_outcome.source_address(), source_address + 16);
    assert_eq!(first_continued_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_continued_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(first_continued_transfer_outcome.transferred_value(), 0x1413_1211);
    assert_eq!(second_continued_transfer_outcome.source_address(), source_address + 20);
    assert_eq!(second_continued_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(second_continued_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(third_continued_transfer_outcome.source_address(), source_address + 24);
    assert_eq!(third_continued_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(third_continued_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_continued_transfer_outcome.source_address(), source_address + 28);
    assert_eq!(fourth_continued_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_continued_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_continued_transfer_outcome.transferred_value(), 0x201F_1E1D);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_ignore_dma_owned_count_and_control_rewrites_after_disable_and_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0CC0;
    let rewrite_transfer_source_address = 0x0200_0D00;
    let disable_transfer_source_address = 0x0200_0D40;
    let enable_transfer_source_address = 0x0200_0D80;
    let rewritten_transfer_unit_count = 2u16;
    let rewritten_control_value = 0xB200u16;
    let rewritten_count_and_control_value = 0xB200_0002u32;
    let disabled_count_and_control_value = 0x3200_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        dma_count_and_control_address,
        rewritten_count_and_control_value,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        disable_transfer_source_address,
        dma_count_and_control_address,
        disabled_count_and_control_value,
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    service_dma_owned_mmio_word_write(
        &mut machine,
        enable_transfer_source_address,
        dma_count_and_control_address,
        rewritten_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), rewritten_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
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
    assert_eq!(first_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(first_relatched_transfer_outcome.transferred_value(), 0x0403_0201);
    assert_eq!(second_relatched_transfer_outcome.source_address(), source_address + 4);
    assert_eq!(second_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(second_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(third_relatched_transfer_outcome.source_address(), source_address + 8);
    assert_eq!(third_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(third_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_relatched_transfer_outcome.source_address(), source_address + 12);
    assert_eq!(fourth_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_relatched_transfer_outcome.transferred_value(), 0x100F_0E0D);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_stop_participating_in_timer_driven_refills_when_dma_owned_control_rewrites_change_timing_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0E00;
    let rewrite_transfer_source_address = 0x0200_0E40;
    let rewritten_transfer_unit_count = 2u16;
    let rewritten_control_value = 0xA640u16;
    let rewritten_count_and_control_value = 0xA640_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        dma_count_and_control_address,
        rewritten_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), rewritten_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                !machine
                    .dma_controller
                    .request_special(register_bank, dma_channel_id)?
            );
            Ok(())
        })
        .unwrap();

    let blocked_refill_step_outcome = machine.step(8).unwrap();
    let channel_a_summary = blocked_refill_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert!(channel_a_summary.dma_refill_requested());
    assert_eq!(blocked_refill_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(blocked_refill_step_outcome.serviced_dma_transfer_count(), 0);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_remain_unbound_after_dma_owned_control_rewrites_re_enable_non_special_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0EC0;
    let rewrite_transfer_source_address = 0x0200_0F00;
    let disable_transfer_source_address = 0x0200_0F40;
    let enable_transfer_source_address = 0x0200_0F80;
    let rewritten_transfer_unit_count = 2u16;
    let rewritten_control_value = 0xA640u16;
    let rewritten_count_and_control_value = 0xA640_0002u32;
    let disabled_count_and_control_value = 0x2640_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_transfer_source_address,
        dma_count_and_control_address,
        rewritten_count_and_control_value,
    );
    service_dma_owned_mmio_word_write(
        &mut machine,
        disable_transfer_source_address,
        dma_count_and_control_address,
        disabled_count_and_control_value,
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        enable_transfer_source_address,
        dma_count_and_control_address,
        rewritten_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), rewritten_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                !machine
                    .dma_controller
                    .request_special(register_bank, dma_channel_id)?
            );
            Ok(())
        })
        .unwrap();

    let blocked_refill_step_outcome = machine.step(8).unwrap();
    let channel_a_summary = blocked_refill_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert!(channel_a_summary.dma_refill_requested());
    assert_eq!(blocked_refill_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(blocked_refill_step_outcome.serviced_dma_transfer_count(), 0);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_rebind_without_re_latching_when_dma_owned_control_rewrites_restore_special_timing_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_1000;
    let rewrite_to_non_special_transfer_source_address = 0x0200_1040;
    let rewrite_to_special_transfer_source_address = 0x0200_1080;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let restored_special_control_value = 0xB200u16;
    let non_special_count_and_control_value = 0xA640_0002u32;
    let restored_special_count_and_control_value = 0xB200_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_non_special_transfer_source_address,
        dma_count_and_control_address,
        non_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_special_transfer_source_address,
        dma_count_and_control_address,
        restored_special_count_and_control_value,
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

    let first_resumed_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_resumed_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let third_resumed_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_resumed_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_resumed_transfer_outcome.source_address(), source_address + 16);
    assert_eq!(first_resumed_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_resumed_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(first_resumed_transfer_outcome.transferred_value(), 0x1413_1211);
    assert_eq!(second_resumed_transfer_outcome.source_address(), source_address + 20);
    assert_eq!(second_resumed_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(second_resumed_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(third_resumed_transfer_outcome.source_address(), source_address + 24);
    assert_eq!(third_resumed_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(third_resumed_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_resumed_transfer_outcome.source_address(), source_address + 28);
    assert_eq!(fourth_resumed_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_resumed_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_resumed_transfer_outcome.transferred_value(), 0x201F_1E1D);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_rebind_from_a_fresh_latch_when_dma_owned_control_rewrites_restore_special_timing_after_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_10C0;
    let rewrite_to_non_special_transfer_source_address = 0x0200_1100;
    let disable_transfer_source_address = 0x0200_1140;
    let restore_special_transfer_source_address = 0x0200_1180;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let restored_special_control_value = 0xB200u16;
    let non_special_count_and_control_value = 0xA640_0002u32;
    let disabled_non_special_count_and_control_value = 0x2640_0002u32;
    let restored_special_count_and_control_value = 0xB200_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_non_special_transfer_source_address,
        dma_count_and_control_address,
        non_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        disable_transfer_source_address,
        dma_count_and_control_address,
        disabled_non_special_count_and_control_value,
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        restore_special_transfer_source_address,
        dma_count_and_control_address,
        restored_special_count_and_control_value,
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
    assert_eq!(first_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(first_relatched_transfer_outcome.transferred_value(), 0x0403_0201);
    assert_eq!(second_relatched_transfer_outcome.source_address(), source_address + 4);
    assert_eq!(second_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(second_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(third_relatched_transfer_outcome.source_address(), source_address + 8);
    assert_eq!(third_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(third_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_relatched_transfer_outcome.source_address(), source_address + 12);
    assert_eq!(fourth_relatched_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(fourth_relatched_transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
    assert_eq!(fourth_relatched_transfer_outcome.transferred_value(), 0x100F_0E0D);
    assert_no_pending_dma(&machine);
}

#[test]
fn timer_driven_refills_resume_without_re_latching_when_dma_owned_control_rewrites_restore_special_timing_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_11C0;
    let rewrite_to_non_special_transfer_source_address = 0x0200_1200;
    let rewrite_to_special_transfer_source_address = 0x0200_1240;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let restored_special_control_value = 0xB200u16;
    let non_special_count_and_control_value = 0xA640_0002u32;
    let restored_special_count_and_control_value = 0xB200_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_non_special_transfer_source_address,
        dma_count_and_control_address,
        non_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_special_transfer_source_address,
        dma_count_and_control_address,
        restored_special_count_and_control_value,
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
fn timer_driven_refills_resume_from_a_fresh_latch_when_dma_owned_control_rewrites_restore_special_timing_after_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_1280;
    let rewrite_to_non_special_transfer_source_address = 0x0200_12C0;
    let disable_transfer_source_address = 0x0200_1300;
    let restore_special_transfer_source_address = 0x0200_1340;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let restored_special_control_value = 0xB200u16;
    let non_special_count_and_control_value = 0xA640_0002u32;
    let disabled_non_special_count_and_control_value = 0x2640_0002u32;
    let restored_special_count_and_control_value = 0xB200_0002u32;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_non_special_transfer_source_address,
        dma_count_and_control_address,
        non_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        disable_transfer_source_address,
        dma_count_and_control_address,
        disabled_non_special_count_and_control_value,
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        restore_special_transfer_source_address,
        dma_count_and_control_address,
        restored_special_count_and_control_value,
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
    assert_eq!(post_resume_channel_a_summary.last_output_sample(), 0x01);
    assert!(!post_resume_channel_a_summary.dma_refill_requested());
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn channel_b_timer_one_refills_resume_without_re_latching_when_dma2_owned_control_rewrites_restore_special_timing_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma2;
    let source_address = 0x0200_1400;
    let rewrite_to_non_special_transfer_source_address = 0x0200_1440;
    let rewrite_to_special_transfer_source_address = 0x0200_1480;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let restored_special_control_value = 0xB200u16;
    let non_special_count_and_control_value = 0xA640_0002u32;
    let restored_special_count_and_control_value = 0xB200_0002u32;
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x6463_6261)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_b_destination_address, 1, 0xB640);

    let first_refill_outcome = machine.step(1).unwrap();
    let first_refill_channel_a_summary = first_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let first_refill_channel_b_summary = first_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(first_refill_channel_a_summary.sample_count(), 0);
    assert_eq!(first_refill_channel_b_summary.sample_count(), 1);
    assert_eq!(first_refill_channel_b_summary.last_output_sample(), 0x61);
    assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_non_special_transfer_source_address,
        dma_count_and_control_address,
        non_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_special_transfer_source_address,
        dma_count_and_control_address,
        restored_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.control_register_offset()),
        restored_special_control_value
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);

    let resumed_refill_outcome = machine.step(8).unwrap();
    let resumed_refill_channel_a_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let resumed_refill_channel_b_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(resumed_refill_channel_a_summary.sample_count(), 0);
    assert_eq!(resumed_refill_channel_b_summary.sample_count(), 8);
    assert_eq!(resumed_refill_channel_b_summary.last_output_sample(), 0x05);
    assert_eq!(resumed_refill_channel_b_summary.first_dma_refill_post_trigger_cycle_count(), Some(3));
    assert!(resumed_refill_channel_b_summary.dma_refill_requested());
    assert!(
        resumed_refill_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(resumed_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(resumed_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);

    let post_resume_audio_step_outcome = machine.step(12).unwrap();
    let post_resume_channel_a_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let post_resume_channel_b_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(post_resume_channel_a_summary.sample_count(), 0);
    assert_eq!(post_resume_channel_b_summary.sample_count(), 12);
    assert_eq!(post_resume_channel_b_summary.last_output_sample(), 0x11);
    assert!(!post_resume_channel_b_summary.dma_refill_requested());
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn channel_b_timer_one_refills_resume_from_a_fresh_latch_when_dma2_owned_control_rewrites_restore_special_timing_after_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma2;
    let source_address = 0x0200_14C0;
    let rewrite_to_non_special_transfer_source_address = 0x0200_1500;
    let disable_transfer_source_address = 0x0200_1540;
    let restore_special_transfer_source_address = 0x0200_1580;
    let rewritten_transfer_unit_count = 2u16;
    let non_special_control_value = 0xA640u16;
    let restored_special_control_value = 0xB200u16;
    let non_special_count_and_control_value = 0xA640_0002u32;
    let disabled_non_special_count_and_control_value = 0x2640_0002u32;
    let restored_special_count_and_control_value = 0xB200_0002u32;
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let dma_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x0403_0201);
    write_word(&mut machine, source_address + 4, 0x0807_0605);
    write_word(&mut machine, source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, source_address + 16, 0x1413_1211);
    write_word(&mut machine, source_address + 20, 0x1817_1615);
    write_word(&mut machine, source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, source_address + 28, 0x201F_1E1D);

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
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x6463_6261)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x0080)
        })
        .unwrap();
    configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_b_destination_address, 1, 0xB640);

    let first_refill_outcome = machine.step(1).unwrap();
    let first_refill_channel_a_summary = first_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let first_refill_channel_b_summary = first_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(first_refill_channel_a_summary.sample_count(), 0);
    assert_eq!(first_refill_channel_b_summary.sample_count(), 1);
    assert_eq!(first_refill_channel_b_summary.last_output_sample(), 0x61);
    assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        rewrite_to_non_special_transfer_source_address,
        dma_count_and_control_address,
        non_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(read_io_halfword(&machine, dma_channel_id.control_register_offset()), non_special_control_value);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        disable_transfer_source_address,
        dma_count_and_control_address,
        disabled_non_special_count_and_control_value,
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(
        &mut machine,
        restore_special_transfer_source_address,
        dma_count_and_control_address,
        restored_special_count_and_control_value,
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
    );
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.control_register_offset()),
        restored_special_control_value
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);

    let resumed_refill_outcome = machine.step(8).unwrap();
    let resumed_refill_channel_a_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let resumed_refill_channel_b_summary = resumed_refill_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(resumed_refill_channel_a_summary.sample_count(), 0);
    assert_eq!(resumed_refill_channel_b_summary.sample_count(), 8);
    assert_eq!(resumed_refill_channel_b_summary.last_output_sample(), 0x05);
    assert_eq!(resumed_refill_channel_b_summary.first_dma_refill_post_trigger_cycle_count(), Some(3));
    assert!(resumed_refill_channel_b_summary.dma_refill_requested());
    assert!(
        resumed_refill_outcome
            .audio_step_outcome()
            .any_dma_refill_requested()
    );
    assert_eq!(resumed_refill_outcome.special_dma_activation_count(), 1);
    assert_eq!(resumed_refill_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);

    let post_resume_audio_step_outcome = machine.step(12).unwrap();
    let post_resume_channel_a_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let post_resume_channel_b_summary = post_resume_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(post_resume_channel_a_summary.sample_count(), 0);
    assert_eq!(post_resume_channel_b_summary.sample_count(), 12);
    assert_eq!(post_resume_channel_b_summary.last_output_sample(), 0x01);
    assert!(!post_resume_channel_b_summary.dma_refill_requested());
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn mixed_dual_channel_refills_resume_with_independent_latch_state_when_control_rewrites_restore_special_timing_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    let channel_a_dma_channel_id = GbaDmaChannelId::Dma1;
    let channel_b_dma_channel_id = GbaDmaChannelId::Dma2;
    let channel_a_source_address = 0x0200_1600;
    let channel_b_source_address = 0x0200_1640;
    let channel_a_rewrite_to_non_special_transfer_source_address = 0x0200_1680;
    let channel_b_rewrite_to_non_special_transfer_source_address = 0x0200_16C0;
    let channel_a_rewrite_to_special_transfer_source_address = 0x0200_1700;
    let channel_b_disable_transfer_source_address = 0x0200_1740;
    let channel_b_restore_special_transfer_source_address = 0x0200_1780;
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
    let channel_a_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset());
    let channel_b_count_and_control_address = GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, channel_a_source_address, 0x0403_0201);
    write_word(&mut machine, channel_a_source_address + 4, 0x0807_0605);
    write_word(&mut machine, channel_a_source_address + 8, 0x0C0B_0A09);
    write_word(&mut machine, channel_a_source_address + 12, 0x100F_0E0D);
    write_word(&mut machine, channel_a_source_address + 16, 0x1413_1211);
    write_word(&mut machine, channel_a_source_address + 20, 0x1817_1615);
    write_word(&mut machine, channel_a_source_address + 24, 0x1C1B_1A19);
    write_word(&mut machine, channel_a_source_address + 28, 0x201F_1E1D);
    write_word(&mut machine, channel_b_source_address, 0xA4A3_A2A1);
    write_word(&mut machine, channel_b_source_address + 4, 0xA8A7_A6A5);
    write_word(&mut machine, channel_b_source_address + 8, 0xACAB_AAA9);
    write_word(&mut machine, channel_b_source_address + 12, 0xB0AF_AEAD);
    write_word(&mut machine, channel_b_source_address + 16, 0xB4B3_B2B1);
    write_word(&mut machine, channel_b_source_address + 20, 0xB8B7_B6B5);
    write_word(&mut machine, channel_b_source_address + 24, 0xBCBB_BAB9);
    write_word(&mut machine, channel_b_source_address + 28, 0xC0BF_BEBD);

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
        channel_a_source_address,
        channel_a_destination_address,
        1,
        0xB640,
    );
    configure_dma_registers(
        &mut machine,
        channel_b_dma_channel_id,
        channel_b_source_address,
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
        channel_a_rewrite_to_non_special_transfer_source_address,
        channel_a_count_and_control_address,
        0xA640_0002,
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(channel_b_dma_channel_id)
    );
    assert_no_pending_dma(&machine);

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
    assert_eq!(
        machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(channel_a_dma_channel_id)
    );
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
    assert_no_pending_dma(&machine);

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
    assert_eq!(resumed_refill_channel_b_summary.last_output_sample(), 0xA5u8 as i8);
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
    assert_eq!(post_resume_channel_b_summary.last_output_sample(), 0xA1u8 as i8);
    assert!(!post_resume_channel_b_summary.dma_refill_requested());
    assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
    assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
    assert_no_pending_dma(&machine);
}
