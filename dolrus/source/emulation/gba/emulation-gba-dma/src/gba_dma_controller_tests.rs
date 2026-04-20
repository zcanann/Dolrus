use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_io::{
    GBA_IO_REGISTER_DMA0CNT_HI_OFFSET, GBA_IO_REGISTER_DMA0SAD_HI_OFFSET, GBA_IO_REGISTER_DMA0SAD_LO_OFFSET, GBA_IO_REGISTER_DMA1CNT_HI_OFFSET,
    GBA_IO_REGISTER_DMA2CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3DAD_HI_OFFSET, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, GbaIoRegisterBank,
};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaController, GbaDmaTransferTiming, GbaDmaTransferWidth};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;

#[test]
fn masks_dma_source_and_destination_addresses_by_channel() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let dma0_source_address = controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x08FF_FFFF)
        .unwrap();
    let dma3_destination_address = controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma3, 0x1FFF_FFFF)
        .unwrap();

    assert_eq!(dma0_source_address, 0x00FF_FFFE);
    assert_eq!(dma3_destination_address, 0x0FFF_FFFE);
    assert_eq!(
        read_word(&register_bank, GBA_IO_REGISTER_DMA0SAD_LO_OFFSET, GBA_IO_REGISTER_DMA0SAD_HI_OFFSET),
        0x00FF_FFFE
    );
    assert_eq!(
        read_word(&register_bank, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, GBA_IO_REGISTER_DMA3DAD_HI_OFFSET),
        0x0FFF_FFFE
    );
}

#[test]
fn expands_zero_transfer_counts_to_channel_defaults() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    let dma0_transfer_unit_count = controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma0, 0)
        .unwrap();
    let dma3_transfer_unit_count = controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma3, 0)
        .unwrap();

    assert_eq!(dma0_transfer_unit_count, 0x4000);
    assert_eq!(dma3_transfer_unit_count, 0x1_0000);
}

#[test]
fn dma_mmio_halfword_writes_route_addresses_count_and_control_through_the_dma_controller() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let channel_id = GbaDmaChannelId::Dma0;
    let (source_lower_register_offset, source_upper_register_offset) = channel_id.source_register_offsets();
    let (destination_lower_register_offset, destination_upper_register_offset) = channel_id.destination_register_offsets();

    controller
        .write_mmio_halfword(&mut register_bank, source_lower_register_offset, 0xFFFF)
        .unwrap();
    controller
        .write_mmio_halfword(&mut register_bank, source_upper_register_offset, 0x08FF)
        .unwrap();
    controller
        .write_mmio_halfword(&mut register_bank, destination_lower_register_offset, 0xFFFF)
        .unwrap();
    controller
        .write_mmio_halfword(&mut register_bank, destination_upper_register_offset, 0x0FFF)
        .unwrap();
    controller
        .write_mmio_halfword(&mut register_bank, channel_id.transfer_unit_count_register_offset(), 2)
        .unwrap();
    controller
        .write_mmio_halfword(&mut register_bank, channel_id.control_register_offset(), 0x8000)
        .unwrap();

    assert_eq!(
        read_word(&register_bank, source_lower_register_offset, source_upper_register_offset),
        0x00FF_FFFE
    );
    assert_eq!(
        read_word(&register_bank, destination_lower_register_offset, destination_upper_register_offset,),
        0x07FF_FFFE
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(channel_id.transfer_unit_count_register_offset()))
            .unwrap(),
        2
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(channel_id.control_register_offset()))
            .unwrap(),
        0x8000
    );
    assert_eq!(controller.pending_channel(), Some(channel_id));
}

#[test]
fn immediate_dma_copies_halfwords_and_disables_on_completion() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0200_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_1122)
        .unwrap();
    memory_map
        .store(0x0200_0002, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_3344)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0200_0000)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0300_0000)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma0, 2)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma0, 0x8000)
        .unwrap();

    let outcomes = service_until_idle(&mut controller, &mut register_bank, &mut memory_map);

    assert_eq!(outcomes.len(), 2);
    assert_eq!(outcomes[0].transfer_width(), GbaDmaTransferWidth::Halfword);
    assert_eq!(outcomes[1].remaining_transfer_unit_count(), 0);
    assert!(outcomes[1].completed_channel_transfer());
    assert_eq!(
        memory_map
            .load(0x0300_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1122
    );
    assert_eq!(
        memory_map
            .load(0x0300_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x3344
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_DMA0CNT_HI_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(controller.pending_channel(), None);
}

#[test]
fn immediate_dma_ignores_bios_window_destinations_instead_of_failing() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];

    bios_bytes[0x0000] = 0x7F;
    bios_bytes[0x0001] = 0x18;
    memory_map.load_bios_bytes(&bios_bytes).unwrap();
    memory_map
        .store(0x0200_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_A5A5)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0200_0000)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0000_0000)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma0, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma0, 0x8000)
        .unwrap();

    let outcomes = service_until_idle(&mut controller, &mut register_bank, &mut memory_map);

    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].destination_address(), 0x0000_0000);
    assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x7F);
    assert_eq!(memory_map.read_u8(0x0000_0001).unwrap(), 0x18);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_DMA0CNT_HI_OFFSET))
            .unwrap(),
        0x0000
    );
    assert_eq!(controller.pending_channel(), None);
}

#[test]
fn repeated_hblank_dma_reloads_the_destination_between_triggers() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0200_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_1111)
        .unwrap();
    memory_map
        .store(0x0200_0002, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_2222)
        .unwrap();
    memory_map
        .store(0x0200_0004, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_3333)
        .unwrap();
    memory_map
        .store(0x0200_0006, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_4444)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0200_0000)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0300_0000)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma1, 2)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma1, 0xA260)
        .unwrap();

    assert!(
        controller
            .request_timing(&register_bank, GbaDmaTransferTiming::HBlank)
            .unwrap()
    );
    service_until_idle(&mut controller, &mut register_bank, &mut memory_map);

    assert_eq!(
        memory_map
            .load(0x0300_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1111
    );
    assert_eq!(
        memory_map
            .load(0x0300_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x2222
    );
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_DMA1CNT_HI_OFFSET))
            .unwrap(),
        0xA260
    );

    assert!(
        controller
            .request_timing(&register_bank, GbaDmaTransferTiming::HBlank)
            .unwrap()
    );
    service_until_idle(&mut controller, &mut register_bank, &mut memory_map);

    assert_eq!(
        memory_map
            .load(0x0300_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x3333
    );
    assert_eq!(
        memory_map
            .load(0x0300_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x4444
    );
}

#[test]
fn requests_dma_interrupts_when_a_channel_finishes() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0200_0010, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_ABCD)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma2, 0x0200_0010)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma2, 0x0300_0010)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma2, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma2, 0xC000)
        .unwrap();

    service_until_idle(&mut controller, &mut register_bank, &mut memory_map);

    assert_eq!(register_bank.interrupt_request(), 0x0400);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_DMA2CNT_HI_OFFSET))
            .unwrap(),
        0x4000
    );
}

#[test]
fn services_lower_numbered_dma_channels_first() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0200_0100, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_1111)
        .unwrap();
    memory_map
        .store(0x0200_0200, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_2222)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0200_0200)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0300_0200)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma1, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma1, 0x8000)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0200_0100)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0300_0100)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma0, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma0, 0x8000)
        .unwrap();

    let first_outcome = controller
        .service_next_active_transfer(&mut register_bank, &mut memory_map)
        .unwrap()
        .unwrap();
    let second_outcome = controller
        .service_next_active_transfer(&mut register_bank, &mut memory_map)
        .unwrap()
        .unwrap();

    assert_eq!(first_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(second_outcome.channel_id(), GbaDmaChannelId::Dma1);
}

#[test]
fn pending_channel_updates_as_transfers_activate_complete_and_disable() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0200_0600, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_1111)
        .unwrap();
    memory_map
        .store(0x0200_0700, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_2222)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma2, 0x0200_0700)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma2, 0x0300_0700)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma2, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma2, 0x8000)
        .unwrap();

    assert_eq!(controller.pending_channel(), Some(GbaDmaChannelId::Dma2));

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0200_0600)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0300_0600)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma0, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma0, 0x8000)
        .unwrap();

    assert_eq!(controller.pending_channel(), Some(GbaDmaChannelId::Dma0));

    let first_outcome = controller
        .service_next_active_transfer(&mut register_bank, &mut memory_map)
        .unwrap()
        .unwrap();

    assert_eq!(first_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(controller.pending_channel(), Some(GbaDmaChannelId::Dma2));

    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma2, 0x0000)
        .unwrap();

    assert_eq!(controller.pending_channel(), None);
}

#[test]
fn exposes_the_pre_transfer_remaining_count_to_custom_dma_destination_stores() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut observed_remaining_transfer_unit_counts = Vec::new();

    memory_map
        .store(0x0200_0500, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_1111)
        .unwrap();
    memory_map
        .store(0x0200_0502, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000_2222)
        .unwrap();

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0200_0500)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma0, 0x0300_0500)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma0, 2)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma0, 0x8000)
        .unwrap();

    while controller
        .service_next_active_transfer_with_destination_store(
            &mut register_bank,
            &mut memory_map,
            |_, memory, destination_address, access_width, transferred_value, remaining_transfer_unit_count| {
                observed_remaining_transfer_unit_counts.push(remaining_transfer_unit_count);
                memory.store(destination_address, access_width, transferred_value)
            },
        )
        .unwrap()
        .is_some()
    {}

    assert_eq!(observed_remaining_transfer_unit_counts, vec![2, 1]);
}

#[test]
fn rejects_the_invalid_dma0_special_timing_trigger() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma0, 0xB000)
        .unwrap();

    assert!(
        !controller
            .request_special(&register_bank, GbaDmaChannelId::Dma0)
            .unwrap()
    );
    assert_eq!(controller.pending_channel(), None);
    assert_eq!(
        register_bank
            .read_halfword(u32::from(GBA_IO_REGISTER_DMA0CNT_HI_OFFSET))
            .unwrap(),
        0xB000
    );
}

#[test]
fn special_dma_requests_can_override_the_active_transfer_unit_count() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    for (source_address, transferred_value) in [
        (0x0200_0300, 0x0000_1111),
        (0x0200_0302, 0x0000_2222),
        (0x0200_0304, 0x0000_3333),
        (0x0200_0306, 0x0000_4444),
    ] {
        memory_map
            .store(source_address, Arm7tdmiMemoryAccessWidth::Halfword, transferred_value)
            .unwrap();
    }

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0200_0300)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0300_0300)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma1, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma1, 0xB000)
        .unwrap();

    assert!(
        controller
            .request_special_with_transfer_unit_count(&register_bank, GbaDmaChannelId::Dma1, 4)
            .unwrap()
    );

    let outcomes = service_until_idle(&mut controller, &mut register_bank, &mut memory_map);

    assert_eq!(outcomes.len(), 4);
    assert_eq!(outcomes[0].remaining_transfer_unit_count(), 3);
    assert_eq!(outcomes[3].remaining_transfer_unit_count(), 0);
    assert!(outcomes[3].completed_channel_transfer());
    assert_eq!(
        memory_map
            .load(0x0300_0300, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1111
    );
    assert_eq!(
        memory_map
            .load(0x0300_0306, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x4444
    );
}

#[test]
fn special_dma_requests_can_override_the_active_transfer_width_and_destination_control() {
    let mut controller = GbaDmaController::new();
    let mut register_bank = GbaIoRegisterBank::new();
    let mut memory_map = GbaMemoryMap::new().unwrap();

    for (source_address, transferred_value) in [
        (0x0200_0400, 0x1111_2222),
        (0x0200_0404, 0x3333_4444),
        (0x0200_0408, 0x5555_6666),
        (0x0200_040C, 0x7777_8888),
    ] {
        memory_map
            .store(source_address, Arm7tdmiMemoryAccessWidth::Word, transferred_value)
            .unwrap();
    }

    controller
        .write_source_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0200_0400)
        .unwrap();
    controller
        .write_destination_address(&mut register_bank, GbaDmaChannelId::Dma1, 0x0300_0400)
        .unwrap();
    controller
        .write_transfer_unit_count(&mut register_bank, GbaDmaChannelId::Dma1, 1)
        .unwrap();
    controller
        .write_control(&mut register_bank, GbaDmaChannelId::Dma1, 0xB200)
        .unwrap();

    assert!(
        controller
            .request_special_with_options(
                &register_bank,
                GbaDmaChannelId::Dma1,
                GbaDmaActivationOptions::new()
                    .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                    .with_transfer_unit_count_override(4)
                    .with_transfer_width_override(GbaDmaTransferWidth::Word),
            )
            .unwrap()
    );

    let outcomes = service_until_idle(&mut controller, &mut register_bank, &mut memory_map);

    assert_eq!(outcomes.len(), 4);
    assert_eq!(outcomes[0].transfer_width(), GbaDmaTransferWidth::Word);
    assert!(
        outcomes
            .iter()
            .all(|outcome| outcome.destination_address() == 0x0300_0400)
    );
    assert_eq!(outcomes[0].source_address(), 0x0200_0400);
    assert_eq!(outcomes[3].source_address(), 0x0200_040C);
    assert_eq!(outcomes[3].transferred_value(), 0x7777_8888);
    assert_eq!(
        memory_map
            .load(0x0300_0400, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x7777_8888
    );
}

fn read_word(
    register_bank: &GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
) -> u32 {
    u32::from(
        register_bank
            .read_halfword(u32::from(lower_register_offset))
            .unwrap(),
    ) | (u32::from(
        register_bank
            .read_halfword(u32::from(upper_register_offset))
            .unwrap(),
    ) << 16)
}

fn service_until_idle(
    controller: &mut GbaDmaController,
    register_bank: &mut GbaIoRegisterBank,
    memory_map: &mut GbaMemoryMap,
) -> Vec<crate::GbaDmaTransferStepOutcome> {
    let mut outcomes = Vec::new();

    while let Some(outcome) = controller
        .service_next_active_transfer(register_bank, memory_map)
        .unwrap()
    {
        outcomes.push(outcome);
    }

    outcomes
}
