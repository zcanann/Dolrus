use emulation_gba_dma::GbaDmaChannelId;

use super::super::super::GbaMachine;
use super::super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, assert_no_pending_dma, configure_dma_registers, read_halfword,
    service_dma_owned_mmio_halfword_write, service_dma_owned_mmio_word_write, write_halfword,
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
fn dma_owned_source_lower_halfword_rewrites_do_not_retarget_an_enabled_special_channel_before_activation() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let original_source_address = 0x0200_1200;
    let rewritten_source_address = 0x0200_1240;
    let rewrite_transfer_source_address = 0x0200_1280;
    let destination_address = 0x0300_1200;
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();

    write_halfword(&mut machine, original_source_address, 0x1111);
    write_halfword(&mut machine, rewritten_source_address, 0xAAAA);
    write_halfword(&mut machine, rewrite_transfer_source_address, rewritten_source_address as u16);
    configure_dma_registers(&mut machine, dma_channel_id, original_source_address, destination_address, 1, 0xB000);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(source_lower_register_offset),
        rewritten_source_address as u16,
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
fn dma_owned_destination_lower_halfword_rewrites_take_effect_after_the_next_repeated_increment_reload_completion() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_1300;
    let rewrite_transfer_source_address = 0x0200_1340;
    let original_destination_address = 0x0300_1300;
    let rewritten_destination_address = 0x0300_1400;
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();

    write_halfword(&mut machine, source_address, 0x1111);
    write_halfword(&mut machine, source_address + 2, 0x2222);
    write_halfword(&mut machine, source_address + 4, 0x3333);
    write_halfword(&mut machine, rewrite_transfer_source_address, rewritten_destination_address as u16);
    configure_dma_registers(&mut machine, dma_channel_id, source_address, original_destination_address, 1, 0xA260);

    let first_step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(first_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(first_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, original_destination_address), 0x1111);

    service_dma_owned_mmio_halfword_write(
        &mut machine,
        rewrite_transfer_source_address,
        GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
        rewritten_destination_address as u16,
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
