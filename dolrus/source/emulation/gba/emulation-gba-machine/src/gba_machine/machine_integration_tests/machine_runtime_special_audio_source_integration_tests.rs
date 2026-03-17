use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferWidth};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{GBA_IO_START_ADDRESS, assert_no_pending_dma, configure_dma_registers, service_dma_owned_mmio_word_write, write_word};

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
