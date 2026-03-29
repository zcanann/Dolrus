use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_io::{GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaAffineBackgroundReferenceHalfword};

use super::super::GbaMachine;

pub(super) const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
pub(super) const GBA_PPU_HDRAW_CYCLE_COUNT: u32 = 1008;
pub(super) const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

pub(super) fn configure_dma_channel(
    machine: &mut GbaMachine,
    channel_id: GbaDmaChannelId,
    control_value: u16,
) {
    configure_dma_registers(machine, channel_id, 0x0200_0000, 0x0300_0000, 1, control_value);
}

pub(super) fn configure_mode_3_identity_background(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0403)?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pd,
                0x0100,
            )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::X,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::Y,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_no_pending_dma(machine: &GbaMachine) {
    assert_eq!(machine.dma_controller.pending_channel(), None);
}

pub(super) fn configure_dma_registers(
    machine: &mut GbaMachine,
    channel_id: GbaDmaChannelId,
    source_address: u32,
    destination_address: u32,
    transfer_unit_count: u16,
    control_value: u16,
) {
    let source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.source_register_offsets().0);
    let destination_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.destination_register_offsets().0);
    let count_and_control_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.transfer_unit_count_register_offset());
    let count_and_control_value = u32::from(transfer_unit_count) | (u32::from(control_value) << 16);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(source_register_address, Arm7tdmiMemoryAccessWidth::Word, source_address)?;
            memory.store(destination_register_address, Arm7tdmiMemoryAccessWidth::Word, destination_address)?;
            memory.store(count_and_control_register_address, Arm7tdmiMemoryAccessWidth::Word, count_and_control_value)
        })
        .unwrap();
}

pub(super) fn service_dma_owned_mmio_word_write(
    machine: &mut GbaMachine,
    source_address: u32,
    destination_address: u32,
    transferred_value: u32,
) {
    write_word(machine, source_address, transferred_value);
    configure_dma_registers(machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let dma0_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma0_transfer_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(dma0_transfer_outcome.destination_address(), destination_address);
}

pub(super) fn service_dma_owned_mmio_halfword_write(
    machine: &mut GbaMachine,
    source_address: u32,
    destination_address: u32,
    transferred_value: u16,
) {
    write_halfword(machine, source_address, transferred_value);
    configure_dma_registers(machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let dma0_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma0_transfer_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(dma0_transfer_outcome.destination_address(), destination_address);
}

pub(super) fn initialize_arm7tdmi_instruction_execution(
    machine: &mut GbaMachine,
    instruction_address: u32,
) {
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();
}

pub(super) fn read_halfword(
    machine: &GbaMachine,
    address: u32,
) -> u16 {
    let lower_byte = machine.memory_map.read_u8(address).unwrap();
    let upper_byte = machine.memory_map.read_u8(address + 1).unwrap();

    u16::from_le_bytes([lower_byte, upper_byte])
}

pub(super) fn write_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: u16,
) {
    let [lower_byte, upper_byte] = value.to_le_bytes();
    machine.memory_map.write_u8(address, lower_byte).unwrap();
    machine.memory_map.write_u8(address + 1, upper_byte).unwrap();
}

pub(super) fn write_word(
    machine: &mut GbaMachine,
    address: u32,
    value: u32,
) {
    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    machine.memory_map.write_u8(address + 2, byte_2).unwrap();
    machine.memory_map.write_u8(address + 3, byte_3).unwrap();
}

pub(super) fn read_io_halfword(
    machine: &GbaMachine,
    register_offset: u16,
) -> u16 {
    read_halfword(machine, GBA_IO_START_ADDRESS + u32::from(register_offset))
}

pub(super) fn step_machine_until_executed_arm7tdmi_instruction_count(
    machine: &mut GbaMachine,
    target_instruction_count: u32,
) -> (u32, u32) {
    let mut executed_instruction_count = 0u32;
    let mut serviced_dma_transfer_count = 0u32;

    for _step_index in 0..256 {
        if executed_instruction_count >= target_instruction_count {
            break;
        }

        let step_outcome = machine.step(1).unwrap();
        executed_instruction_count += step_outcome.executed_arm7tdmi_instruction_count();
        serviced_dma_transfer_count += step_outcome.serviced_dma_transfer_count();
    }

    assert_eq!(executed_instruction_count, target_instruction_count);
    (executed_instruction_count, serviced_dma_transfer_count)
}
