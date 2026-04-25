use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_cartridge::GbaCartridgeEepromCommandState;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET, GBA_IO_REGISTER_BG3X_LO_OFFSET,
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET,
    GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundReferenceAxis,
};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode};
use emulation_gba_timers::GbaTimerId;

use super::super::{GbaMachine, arm7tdmi_timing::GbaMachineArm7tdmiFetchKind};
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, assert_no_pending_dma, build_test_cartridge_rom, configure_dma_registers,
    initialize_arm7tdmi_instruction_execution, read_halfword, read_io_halfword, service_dma_owned_mmio_halfword_write,
    step_machine_until_executed_arm7tdmi_instruction_count, write_halfword, write_halfword_bytes_to_rom, write_word,
};

const GBA_EEPROM_SETTLE_CYCLES: u32 = 115_000;
const OWNER_ROM_EEPROM_BUSY_POLL_HELPER_ADDRESS: u32 = 0x0800_0200;
const OWNER_ROM_EEPROM_BUSY_POLL_HELPER_RETURN_SENTINEL_ADDRESS: u32 = 0x0800_0300;
const OWNER_ROM_EEPROM_BUSY_POLL_HELPER_STACK_POINTER: u32 = 0x0300_7F00;
const OWNER_ROM_DMA_HELPER_START_ADDRESS: u32 = 0x081D_A72C;
const OWNER_ROM_EEPROM_READ_HELPER_ADDRESS: u32 = 0x081D_A7AC;
const OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS: u32 = 0x081D_A900;
const OWNER_ROM_HELPER_CONFIG_POINTER_ADDRESS: u32 = 0x0300_1BD0;
const OWNER_ROM_HELPER_CONFIG_ADDRESS: u32 = 0x0200_0300;
const OWNER_ROM_HELPER_STACK_POINTER: u32 = 0x0300_7CB4;
const OWNER_ROM_HELPER_BYTE_COUNT: usize = 0x0138;

#[test]
fn services_immediate_dma_transfers_through_the_machine_memory_map() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0000, 0x1122);
    write_halfword(&mut machine, 0x0200_0002, 0x3344);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma0, 0x0200_0000)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma0, 0x0300_0000)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma0, 2)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma0, 0x8000)
        })
        .unwrap();

    let first_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let second_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(second_outcome.remaining_transfer_unit_count(), 0);
    assert!(second_outcome.completed_channel_transfer());
    assert_eq!(read_halfword(&machine, 0x0300_0000), 0x1122);
    assert_eq!(read_halfword(&machine, 0x0300_0002), 0x3344);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_dma_transfers_from_io_sources_through_the_machine_memory_map() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET);
    let destination_address = 0x0300_0100;

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0403)
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma3, source_address, destination_address, 1, 0x8000);

    let dma_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma_transfer_outcome.channel_id(), GbaDmaChannelId::Dma3);
    assert_eq!(dma_transfer_outcome.source_address(), source_address);
    assert_eq!(dma_transfer_outcome.destination_address(), destination_address);
    assert_eq!(dma_transfer_outcome.transferred_value(), 0x0403);
    assert_eq!(read_halfword(&machine, destination_address), 0x0403);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_dma3_driven_eeprom_write_and_read_round_trips_through_the_machine() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    let expected_block_bytes = [0xCA, 0xFE, 0xBA, 0xBE, 0x12, 0x34, 0x56, 0x78];
    let block_index = 0x0040;
    let address_bit_count = 10;
    let write_command_source_address = 0x0200_0200;
    let read_command_source_address = 0x0200_0400;
    let read_response_destination_address = 0x0200_0600;

    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    for (command_bit_index, command_bit) in eeprom_write_command_bits(block_index, address_bit_count, expected_block_bytes)
        .into_iter()
        .enumerate()
    {
        write_halfword(&mut machine, write_command_source_address + ((command_bit_index as u32) * 2), command_bit);
    }
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma3,
        write_command_source_address,
        0x0D00_0000,
        (2 + address_bit_count + 64 + 1) as u16,
        0x8000,
    );

    let write_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(write_summary.serviced_transfer_count(), 77);
    assert!(write_summary.audio_mmio_timed_replay_safe());
    assert_no_pending_dma(&machine);

    for (command_bit_index, command_bit) in eeprom_read_command_bits(block_index, address_bit_count)
        .into_iter()
        .enumerate()
    {
        write_halfword(&mut machine, read_command_source_address + ((command_bit_index as u32) * 2), command_bit);
    }
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma3,
        read_command_source_address,
        0x0D00_0000,
        (2 + address_bit_count + 1) as u16,
        0x8000,
    );

    let read_command_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(read_command_summary.serviced_transfer_count(), 13);
    assert!(read_command_summary.audio_mmio_timed_replay_safe());
    assert_no_pending_dma(&machine);

    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma3, 0x0D00_0000, read_response_destination_address, 68, 0x8000);

    let read_response_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(read_response_summary.serviced_transfer_count(), 68);
    assert!(read_response_summary.audio_mmio_timed_replay_safe());
    for padding_bit_index in 0..4u32 {
        assert_eq!(read_halfword(&machine, read_response_destination_address + (padding_bit_index * 2)), 0);
    }
    assert_eq!(
        read_dma_eeprom_response_block_bytes(&machine, read_response_destination_address),
        expected_block_bytes
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn services_owner_rom_like_high_block_dma3_eeprom_round_trips_and_reports_the_expected_bit_address() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    let expected_block_bytes = [0xA5, 0x5A, 0xC3, 0x3C, 0x96, 0x69, 0xF0, 0x0F];
    let block_index = 0x0359;
    let address_bit_count = 10;
    let write_command_source_address = 0x0200_0800;
    let read_command_source_address = 0x0200_0A00;
    let read_response_destination_address = 0x0200_0C00;

    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    for (command_bit_index, command_bit) in eeprom_write_command_bits(block_index, address_bit_count, expected_block_bytes)
        .into_iter()
        .enumerate()
    {
        write_halfword(&mut machine, write_command_source_address + ((command_bit_index as u32) * 2), command_bit);
    }
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma3,
        write_command_source_address,
        0x0D00_0000,
        (2 + address_bit_count + 64 + 1) as u16,
        0x8000,
    );
    machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    for (command_bit_index, command_bit) in eeprom_read_command_bits(block_index, address_bit_count)
        .into_iter()
        .enumerate()
    {
        write_halfword(&mut machine, read_command_source_address + ((command_bit_index as u32) * 2), command_bit);
    }
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma3,
        read_command_source_address,
        0x0D00_0000,
        (2 + address_bit_count + 1) as u16,
        0x8000,
    );
    machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    let eeprom_state = machine
        .cartridge_hardware_state()
        .unwrap()
        .unwrap()
        .eeprom_state()
        .unwrap();
    assert_eq!(eeprom_state.read_bit_address(), 0x0000_D640);
    assert_eq!(eeprom_state.read_bits_remaining(), 68);
    assert_eq!(eeprom_state.storage_byte_count(), 0x2000);

    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma3, 0x0D00_0000, read_response_destination_address, 68, 0x8000);
    let read_response_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(read_response_summary.serviced_transfer_count(), 68);
    assert!(read_response_summary.audio_mmio_timed_replay_safe());
    for padding_bit_index in 0..4u32 {
        assert_eq!(read_halfword(&machine, read_response_destination_address + (padding_bit_index * 2)), 0);
    }
    assert_eq!(
        read_dma_eeprom_response_block_bytes(&machine, read_response_destination_address),
        expected_block_bytes
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn machine_step_advances_eeprom_busy_status_until_the_settle_window_elapses() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    let block_index = 0x0040;
    let address_bit_count = 10;
    let write_command_source_address = 0x0200_0200;

    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    for (command_bit_index, command_bit) in eeprom_write_command_bits(block_index, address_bit_count, [0xCA, 0xFE, 0xBA, 0xBE, 0x12, 0x34, 0x56, 0x78])
        .into_iter()
        .enumerate()
    {
        write_halfword(&mut machine, write_command_source_address + ((command_bit_index as u32) * 2), command_bit);
    }
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma3,
        write_command_source_address,
        0x0D00_0000,
        (2 + address_bit_count + 64 + 1) as u16,
        0x8000,
    );

    machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(
        machine
            .memory_map
            .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0
    );

    machine.step(GBA_EEPROM_SETTLE_CYCLES - 1).unwrap();
    assert_eq!(
        machine
            .memory_map
            .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0
    );

    machine.step(1).unwrap();
    assert_eq!(
        machine
            .memory_map
            .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        1
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_like_eeprom_busy_poll_helper_waits_for_ready_then_returns() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom((OWNER_ROM_EEPROM_BUSY_POLL_HELPER_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize);
    let block_index = 0x0040;
    let address_bit_count = 10;
    let write_command_source_address = 0x0200_0200;

    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    copy_owner_rom_eeprom_busy_poll_helper_bytes(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_EEPROM_BUSY_POLL_HELPER_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_EEPROM_BUSY_POLL_HELPER_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    for (command_bit_index, command_bit) in eeprom_write_command_bits(block_index, address_bit_count, [0xCA, 0xFE, 0xBA, 0xBE, 0x12, 0x34, 0x56, 0x78])
        .into_iter()
        .enumerate()
    {
        write_halfword(&mut machine, write_command_source_address + ((command_bit_index as u32) * 2), command_bit);
    }
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma3,
        write_command_source_address,
        0x0D00_0000,
        (2 + address_bit_count + 64 + 1) as u16,
        0x8000,
    );
    machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(
        machine
            .memory_map
            .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0
    );

    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_EEPROM_BUSY_POLL_HELPER_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_EEPROM_BUSY_POLL_HELPER_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_EEPROM_BUSY_POLL_HELPER_ADDRESS + 4)
        })
        .unwrap();

    let reached_return_before_ready =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_EEPROM_BUSY_POLL_HELPER_RETURN_SENTINEL_ADDRESS, 4096);
    assert!(!reached_return_before_ready);
    let current_instruction_address = machine
        .runtime_state()
        .unwrap()
        .current_instruction_address()
        .unwrap();
    assert!(
        [
            OWNER_ROM_EEPROM_BUSY_POLL_HELPER_ADDRESS + 4,
            OWNER_ROM_EEPROM_BUSY_POLL_HELPER_ADDRESS + 6,
            OWNER_ROM_EEPROM_BUSY_POLL_HELPER_ADDRESS + 8,
            OWNER_ROM_EEPROM_BUSY_POLL_HELPER_ADDRESS + 10,
        ]
        .contains(&current_instruction_address)
    );

    let reached_return_after_ready = step_machine_until_current_instruction_address(
        &mut machine,
        OWNER_ROM_EEPROM_BUSY_POLL_HELPER_RETURN_SENTINEL_ADDRESS,
        (GBA_EEPROM_SETTLE_CYCLES + 4096) as usize,
    );
    assert!(reached_return_after_ready);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .memory_map
            .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        1
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_eeprom_read_helper_reconstructs_expected_halfwords_through_cpu_dma_and_eeprom_layers() {
    let mut machine = GbaMachine::new().unwrap();
    let helper_block_index: u16 = 0x01D3;
    let destination_address = 0x0200_0100;
    let source_block_bytes = [0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0];
    let expected_destination_halfwords = [0xDEF0, 0x9ABC, 0x5678, 0x1234];
    let mut rom_bytes = build_test_cartridge_rom((OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize);
    let mut save_bytes = vec![0xFF; 0x2000];

    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    copy_owner_rom_eeprom_helper_bytes(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);

    let block_byte_offset = usize::from(helper_block_index) * 8;
    save_bytes[block_byte_offset..block_byte_offset + source_block_bytes.len()].copy_from_slice(&source_block_bytes);

    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.load_cartridge_save_bytes(&save_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_HELPER_CONFIG_POINTER_ADDRESS, OWNER_ROM_HELPER_CONFIG_ADDRESS);
    write_halfword(&mut machine, OWNER_ROM_HELPER_CONFIG_ADDRESS + 4, 0x0400);
    write_halfword(&mut machine, OWNER_ROM_HELPER_CONFIG_ADDRESS + 6, 0x0300);
    machine
        .memory_map
        .write_u8(OWNER_ROM_HELPER_CONFIG_ADDRESS + 8, 10)
        .unwrap();

    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_HELPER_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(0, u32::from(helper_block_index))?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_EEPROM_READ_HELPER_ADDRESS + 4)
        })
        .unwrap();

    let reached_return_sentinel = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS, 4096);

    assert!(reached_return_sentinel);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(read_halfword(&machine, destination_address), expected_destination_halfwords[0]);
    assert_eq!(read_halfword(&machine, destination_address + 2), expected_destination_halfwords[1]);
    assert_eq!(read_halfword(&machine, destination_address + 4), expected_destination_halfwords[2]);
    assert_eq!(read_halfword(&machine, destination_address + 6), expected_destination_halfwords[3]);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0);
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_eeprom_read_helper_supports_consecutive_high_block_reads_without_leaking_dma_or_eeprom_state() {
    let mut machine = GbaMachine::new().unwrap();
    let first_block_index: u16 = 0x01D3;
    let second_block_index: u16 = 0x0254;
    let first_destination_address = 0x0200_0100;
    let second_destination_address = 0x0200_0110;
    let first_source_block_bytes = [0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0];
    let second_source_block_bytes = [0x0F, 0xED, 0xCB, 0xA9, 0x87, 0x65, 0x43, 0x21];
    let mut save_bytes = vec![0xFF; 0x2000];

    write_eeprom_block_bytes(&mut save_bytes, first_block_index, first_source_block_bytes);
    write_eeprom_block_bytes(&mut save_bytes, second_block_index, second_source_block_bytes);
    initialize_owner_rom_eeprom_read_helper_machine(&mut machine, &save_bytes);

    run_owner_rom_eeprom_read_helper(&mut machine, first_block_index, first_destination_address);

    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), OWNER_ROM_HELPER_STACK_POINTER);
    assert_eq!(read_halfword(&machine, first_destination_address), 0xDEF0);
    assert_eq!(read_halfword(&machine, first_destination_address + 2), 0x9ABC);
    assert_eq!(read_halfword(&machine, first_destination_address + 4), 0x5678);
    assert_eq!(read_halfword(&machine, first_destination_address + 6), 0x1234);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0);
    let first_eeprom_state = machine
        .cartridge_hardware_state()
        .unwrap()
        .unwrap()
        .eeprom_state()
        .unwrap();
    assert_eq!(first_eeprom_state.command(), GbaCartridgeEepromCommandState::None);
    assert_eq!(first_eeprom_state.read_bits_remaining(), 0);
    assert_eq!(first_eeprom_state.read_bit_address(), u32::from(first_block_index) * 64);
    assert_no_pending_dma(&machine);

    run_owner_rom_eeprom_read_helper(&mut machine, second_block_index, second_destination_address);

    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), OWNER_ROM_HELPER_STACK_POINTER);
    assert_eq!(read_halfword(&machine, second_destination_address), 0x4321);
    assert_eq!(read_halfword(&machine, second_destination_address + 2), 0x8765);
    assert_eq!(read_halfword(&machine, second_destination_address + 4), 0xCBA9);
    assert_eq!(read_halfword(&machine, second_destination_address + 6), 0x0FED);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0);
    let second_eeprom_state = machine
        .cartridge_hardware_state()
        .unwrap()
        .unwrap()
        .eeprom_state()
        .unwrap();
    assert_eq!(second_eeprom_state.command(), GbaCartridgeEepromCommandState::None);
    assert_eq!(second_eeprom_state.read_bits_remaining(), 0);
    assert_eq!(second_eeprom_state.read_bit_address(), u32::from(second_block_index) * 64);
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_eeprom_read_helper_reconstructs_blank_save_blocks_as_ffff_halfwords_across_low_and_high_reads() {
    let mut machine = GbaMachine::new().unwrap();
    let first_block_index: u16 = 0x004E;
    let second_block_index: u16 = 0x03FF;
    let first_destination_address = 0x0200_0120;
    let second_destination_address = 0x0200_0130;
    let blank_save_bytes = vec![0xFF; 0x2000];

    initialize_owner_rom_eeprom_read_helper_machine(&mut machine, &blank_save_bytes);

    run_owner_rom_eeprom_read_helper(&mut machine, first_block_index, first_destination_address);

    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), OWNER_ROM_HELPER_STACK_POINTER);
    assert_eq!(read_halfword(&machine, first_destination_address), 0xFFFF);
    assert_eq!(read_halfword(&machine, first_destination_address + 2), 0xFFFF);
    assert_eq!(read_halfword(&machine, first_destination_address + 4), 0xFFFF);
    assert_eq!(read_halfword(&machine, first_destination_address + 6), 0xFFFF);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0);
    let first_eeprom_state = machine
        .cartridge_hardware_state()
        .unwrap()
        .unwrap()
        .eeprom_state()
        .unwrap();
    assert_eq!(first_eeprom_state.command(), GbaCartridgeEepromCommandState::None);
    assert_eq!(first_eeprom_state.read_bits_remaining(), 0);
    assert_eq!(first_eeprom_state.read_bit_address(), u32::from(first_block_index) * 64);
    assert_no_pending_dma(&machine);

    run_owner_rom_eeprom_read_helper(&mut machine, second_block_index, second_destination_address);

    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), OWNER_ROM_HELPER_STACK_POINTER);
    assert_eq!(read_halfword(&machine, second_destination_address), 0xFFFF);
    assert_eq!(read_halfword(&machine, second_destination_address + 2), 0xFFFF);
    assert_eq!(read_halfword(&machine, second_destination_address + 4), 0xFFFF);
    assert_eq!(read_halfword(&machine, second_destination_address + 6), 0xFFFF);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0);
    let second_eeprom_state = machine
        .cartridge_hardware_state()
        .unwrap()
        .unwrap()
        .eeprom_state()
        .unwrap();
    assert_eq!(second_eeprom_state.command(), GbaCartridgeEepromCommandState::None);
    assert_eq!(second_eeprom_state.read_bits_remaining(), 0);
    assert_eq!(second_eeprom_state.read_bit_address(), u32::from(second_block_index) * 64);
    assert_no_pending_dma(&machine);
}

#[test]
fn non_io_memory_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0010;
    let destination_address = 0x0300_0010;

    write_word(&mut machine, source_address, 0x5566_7788);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_halfword(&machine, destination_address), 0x7788);
    assert_eq!(read_halfword(&machine, destination_address + 2), 0x5566);
    assert_no_pending_dma(&machine);
}

#[test]
fn non_io_memory_dma_writes_are_recorded_in_arm7tdmi_work_ram_diagnostics() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0010;
    let destination_address = 0x0300_7DE4;

    write_word(&mut machine, source_address, 0x5566_7788);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(13, destination_address))
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let dma_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let formatted_provenance = machine.format_arm7tdmi_current_stack_window_producer_write_provenances();

    assert_eq!(dma_transfer_outcome.destination_address(), destination_address);
    assert_eq!(read_halfword(&machine, destination_address), 0x7788);
    assert_eq!(read_halfword(&machine, destination_address + 2), 0x5566);
    assert!(formatted_provenance.contains("Arm 0x02000010 producer for 0x03007DE4:"));
    assert!(formatted_provenance.contains("provenance: DMA Dma0 transferred 0x55667788 from 0x02000010 to 0x03007DE4; remaining units after transfer=1"));
    assert_no_pending_dma(&machine);
}

#[test]
fn machine_step_services_pending_immediate_dma_before_executing_the_next_instruction() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma0;
    let instruction_address = 0x0200_0300;
    let source_address = 0x0200_0100;
    let destination_address = 0x0300_0100;

    write_word(&mut machine, source_address, 0x5566_7788);
    write_word(&mut machine, instruction_address, 0xE594_6000);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, dma_channel_id, source_address)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, dma_channel_id, destination_address)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, dma_channel_id, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, dma_channel_id, 0x8400)
        })
        .unwrap();

    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(4, destination_address))
        .unwrap();

    let step_outcome = machine.step(1).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x5566_7788);
    assert_eq!(
        machine
            .memory_map
            .load(destination_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn machine_step_services_cpu_triggered_immediate_dma_before_the_following_instruction() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma0;
    let instruction_address = 0x0200_0400;
    let source_address = 0x0200_0200;
    let destination_address = 0x0300_0200;
    let (source_lower_register_offset, _) = dma_channel_id.source_register_offsets();
    let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();
    let dma_count_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, source_address, 0x89AB_CDEF);
    write_word(&mut machine, instruction_address, 0xE581_0000);
    write_word(&mut machine, instruction_address + 4, 0xE582_4000);
    write_word(&mut machine, instruction_address + 8, 0xE583_5000);
    write_word(&mut machine, instruction_address + 12, 0xE594_6000);

    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(source_lower_register_offset))?;
            register_file.write_register(2, GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset))?;
            register_file.write_register(3, dma_count_register_address)?;
            register_file.write_register(4, destination_address)?;
            register_file.write_register(5, 0x8400_0001)
        })
        .unwrap();

    let (executed_instruction_count, serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 4);

    assert_eq!(executed_instruction_count, 4);
    assert_eq!(serviced_dma_transfer_count, 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x89AB_CDEF);
    assert_eq!(
        machine
            .memory_map
            .load(destination_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x89AB_CDEF
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn services_hblank_activated_dma_transfers_through_the_machine_memory_map() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0040, 0x7B7B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma1, 0x0200_0040)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma1, 0x0300_0040)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma1, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma1, 0xA000)
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, 0x0300_0040), 0x7B7B);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_fifo_targeted_special_dma_through_the_audio_controller() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_0080, 0x1122_3344);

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
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma1, 0x0200_0080)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma1, 0x0400_00A0)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma1, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma1, 0xB640)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert!(
                machine
                    .dma_controller
                    .request_special(register_bank, GbaDmaChannelId::Dma1)?
            );
            Ok(())
        })
        .unwrap();

    let dma_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let first_audio_step_outcome = machine.step(1).unwrap();
    let continued_audio_step_outcome = machine.step(3).unwrap();
    let first_channel_a_summary = first_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let continued_channel_a_summary = continued_audio_step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

    assert_eq!(dma_transfer_outcome.destination_address(), 0x0400_00A0);
    assert_eq!(dma_transfer_outcome.transferred_value(), 0x1122_3344);
    assert!(dma_transfer_outcome.completed_channel_transfer());
    assert_eq!(first_channel_a_summary.sample_count(), 1);
    assert_eq!(first_channel_a_summary.last_output_sample(), 0x44);
    assert_eq!(continued_channel_a_summary.sample_count(), 3);
    assert_eq!(continued_channel_a_summary.last_output_sample(), 0x11);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_immediate_dma_transfers_into_timer_mmio_through_the_machine_dispatch() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_00C0;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET);

    write_word(&mut machine, source_address, 0x00C0_FFFE);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let dma_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma_transfer_outcome.destination_address(), destination_address);
    assert_eq!(machine.timer_controller.reload_value(GbaTimerId::Timer0), 0xFFFE);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_TM0CNT_LO_OFFSET), 0xFFFE);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_TM0CNT_HI_OFFSET), 0x00C0);
    assert_no_pending_dma(&machine);

    let first_step_outcome = machine.step(1).unwrap();
    let second_step_outcome = machine.step(1).unwrap();

    assert_eq!(
        first_step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        0
    );
    assert_eq!(
        second_step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        1
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn timer_mmio_dma_writes_are_reported_as_audio_replay_unsafe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_00C0;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET);

    write_word(&mut machine, source_address, 0x00C0_FFFE);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(!service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(machine.timer_controller.reload_value(GbaTimerId::Timer0), 0xFFFE);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_TM0CNT_LO_OFFSET), 0xFFFE);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_TM0CNT_HI_OFFSET), 0x00C0);
    assert_no_pending_dma(&machine);
}

#[test]
fn key_control_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_00D0;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    assert!(!machine.press_key(GbaKey::A).unwrap());
    write_halfword(&mut machine, source_address, 0x4000 | GbaKey::A.bit_mask());
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_KEYCNT_OFFSET), 0x4001);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn affine_reference_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_00D8;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_BG3X_LO_OFFSET);

    write_word(&mut machine, source_address, 0x8ABC_4567);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BG3X_LO_OFFSET), 0x4567);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_BG3X_HI_OFFSET), 0x8ABC);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            let affine_reference = machine.ppu_controller.read_affine_background_reference(
                register_bank,
                GbaAffineBackgroundId::Background3,
                GbaAffineBackgroundReferenceAxis::X,
            )?;

            assert_eq!(affine_reference.raw_register_value(), 0x8ABC_4567);
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn display_status_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_00E8;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VCounter.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.set_vertical_count_value(3);
            register_bank.set_display_status_value(0x0002);
            Ok(())
        })
        .unwrap();
    write_halfword(&mut machine, source_address, 0x0330);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_DISPSTAT_OFFSET), 0x0336);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn interrupt_enable_and_flag_dma_word_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0120;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET);
    let timer0_interrupt_mask = GbaInterruptKind::Timer0.bit_mask();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(timer0_interrupt_mask);
            Ok(())
        })
        .unwrap();
    write_word(&mut machine, source_address, u32::from(timer0_interrupt_mask));
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IE_OFFSET), timer0_interrupt_mask);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IF_OFFSET), timer0_interrupt_mask);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), timer0_interrupt_mask);
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn interrupt_master_enable_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0128;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET);
    let timer0_interrupt_mask = GbaInterruptKind::Timer0.bit_mask();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), timer0_interrupt_mask)?;
            register_bank.request_interrupts(timer0_interrupt_mask);
            Ok(())
        })
        .unwrap();
    write_halfword(&mut machine, source_address, 1);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), timer0_interrupt_mask);
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn interrupt_flag_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0130;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET);
    let timer0_interrupt_mask = GbaInterruptKind::Timer0.bit_mask();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), timer0_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(timer0_interrupt_mask);
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(2);
    write_halfword(&mut machine, source_address, timer0_interrupt_mask);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IF_OFFSET), 0);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn waitstate_control_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0138;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);

    write_halfword(&mut machine, source_address, 0x0414);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414);
    assert_no_pending_dma(&machine);
}

#[test]
fn hidden_exwaitcnt_hi_dma_writes_are_reported_as_audio_replay_safe_dma_work_and_change_following_ewram_fetch_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_013C;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET);

    write_halfword(&mut machine, source_address, 0x0C00);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 3);
            assert_eq!(register_bank.ewram_word_waitstate_cycles(), 7);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(0x0200_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x0000_0000);
            let timing_outcome = memory.finish_instruction_cycle_counting()?;

            assert_eq!(timing_outcome.total_cycle_count(), 8);
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn hidden_exwaitcnt_word_dma_writes_ignore_the_low_halfword_but_are_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0144;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET);

    write_word(&mut machine, source_address, 0x0C00_ABCD);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(read_io_halfword(&machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(read_io_halfword(&machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 3);
            assert_eq!(register_bank.ewram_word_waitstate_cycles(), 7);
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_execution_context(|_register_file, memory| {
            memory.begin_instruction_cycle_counting(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Arm, None)?;
            assert_eq!(memory.load(0x0200_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x0000_0000);
            let timing_outcome = memory.finish_instruction_cycle_counting()?;

            assert_eq!(timing_outcome.total_cycle_count(), 8);
            Ok(())
        })
        .unwrap();
    assert_no_pending_dma(&machine);
}

#[test]
fn system_control_dma_halfword_writes_remain_audio_replay_unsafe_but_do_not_enter_stop() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0140;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();
    write_halfword(&mut machine, source_address, 0x8001);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8000);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(!service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 1);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x0001);
            Ok(())
        })
        .unwrap();

    machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_no_pending_dma(&machine);
}

#[test]
fn system_control_dma_word_writes_ignore_low_power_side_effects_and_preserve_upper_halfword() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_0148;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET);
    let system_control_upper_halfword_offset = GBA_IO_REGISTER_POSTFLG_OFFSET + 2;

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();
    write_word(&mut machine, source_address, 0xABCD_0001);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(!service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_POSTFLG_OFFSET), 0x0001);
    assert_eq!(read_io_halfword(&machine, system_control_upper_halfword_offset), 0xABCD);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_immediate_dma_transfers_into_joybus_transmit_mmio_through_the_machine_dispatch() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_00E0;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET);

    write_word(&mut machine, source_address, 0x1122_3344);
    machine.write_serial_mode_control(0xC000).unwrap();
    machine.write_serial_joybus_status(0x0030).unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let dma_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();
    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(dma_transfer_outcome.destination_address(), destination_address);
    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_status(), 0x0038);
    assert_eq!(serial_port_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(machine.pending_serial_joybus_host_command().unwrap(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(serial_port_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert_no_pending_dma(&machine);
}

#[test]
fn joybus_transmit_dma_writes_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let source_address = 0x0200_00E0;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET);

    write_word(&mut machine, source_address, 0x1122_3344);
    machine.write_serial_mode_control(0xC000).unwrap();
    machine.write_serial_joybus_status(0x0030).unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, source_address, destination_address, 1, 0x8400);

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();
    let serial_port_state = machine.serial_port_state().unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_status(), 0x0038);
    assert_eq!(serial_port_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(machine.pending_serial_joybus_host_command().unwrap(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(serial_port_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert_no_pending_dma(&machine);
}

#[test]
fn services_immediate_dma_transfers_into_dma_count_and_control_mmio_then_runs_the_enabled_channel() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_00F0;
    let transfer_configuration_address = 0x0200_00F8;
    let destination_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());
    let final_destination_address = 0x0300_00F0;

    write_word(&mut machine, source_address, 0x5566_7788);
    write_word(&mut machine, transfer_configuration_address, 0x8400_0001);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, dma_channel_id, source_address)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, dma_channel_id, final_destination_address)
        })
        .unwrap();

    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma0,
        transfer_configuration_address,
        destination_address,
        1,
        0x8400,
    );

    let dma0_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma0_transfer_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(dma0_transfer_outcome.destination_address(), destination_address);
    assert_eq!(machine.dma_controller.pending_channel(), Some(dma_channel_id));

    let dma1_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma1_transfer_outcome.channel_id(), dma_channel_id);
    assert_eq!(dma1_transfer_outcome.transferred_value(), 0x5566_7788);
    assert_eq!(read_halfword(&machine, final_destination_address), 0x7788);
    assert_eq!(read_halfword(&machine, final_destination_address + 2), 0x5566);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_immediate_dma_halfword_transfers_into_dma_count_then_control_mmio_then_runs_the_enabled_channel() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0150;
    let count_source_address = 0x0200_0158;
    let control_source_address = 0x0200_015A;
    let count_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());
    let control_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.control_register_offset());
    let final_destination_address = 0x0300_0150;

    write_word(&mut machine, source_address, 0x5566_7788);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, dma_channel_id, source_address)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, dma_channel_id, final_destination_address)
        })
        .unwrap();

    service_dma_owned_mmio_halfword_write(&mut machine, count_source_address, count_register_address, 1);

    assert_eq!(machine.dma_controller.pending_channel(), None);
    assert_eq!(read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()), 1);

    service_dma_owned_mmio_halfword_write(&mut machine, control_source_address, control_register_address, 0x8400);

    assert_eq!(machine.dma_controller.pending_channel(), Some(dma_channel_id));

    let dma1_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma1_transfer_outcome.channel_id(), dma_channel_id);
    assert_eq!(dma1_transfer_outcome.transferred_value(), 0x5566_7788);
    assert_eq!(read_halfword(&machine, final_destination_address), 0x7788);
    assert_eq!(read_halfword(&machine, final_destination_address + 2), 0x5566);
    assert_no_pending_dma(&machine);
}

#[test]
fn services_immediate_dma_transfers_into_dma_control_mmio_and_refreshes_audio_dma_bindings() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let transfer_configuration_address = 0x0200_0110;
    let count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, transfer_configuration_address, 0xB640_0001);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_destination_address(register_bank, dma_channel_id, 0x0400_00A0)
        })
        .unwrap();
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma0,
        transfer_configuration_address,
        count_and_control_address,
        1,
        0x8400,
    );

    let dma0_transfer_outcome = machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(dma0_transfer_outcome.channel_id(), GbaDmaChannelId::Dma0);
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
}

#[test]
fn services_immediate_dma_halfword_transfers_into_dma_control_mmio_and_refreshes_audio_dma_bindings() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let control_source_address = 0x0200_0160;
    let control_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.control_register_offset());

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, dma_channel_id, 1)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, dma_channel_id, 0x0400_00A0)
        })
        .unwrap();

    service_dma_owned_mmio_halfword_write(&mut machine, control_source_address, control_register_address, 0xB640);

    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);
}

#[test]
fn dma_control_rewrites_are_reported_as_audio_replay_safe_dma_work() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let transfer_configuration_address = 0x0200_0110;
    let count_and_control_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());

    write_word(&mut machine, transfer_configuration_address, 0xB640_0001);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_destination_address(register_bank, dma_channel_id, 0x0400_00A0)
        })
        .unwrap();
    configure_dma_registers(
        &mut machine,
        GbaDmaChannelId::Dma0,
        transfer_configuration_address,
        count_and_control_address,
        1,
        0x8400,
    );

    let service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();

    assert_eq!(service_summary.serviced_transfer_count(), 1);
    assert!(service_summary.audio_mmio_timed_replay_safe());
    assert_eq!(machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], Some(dma_channel_id));
    assert_no_pending_dma(&machine);
}

fn initialize_owner_rom_eeprom_read_helper_machine(
    machine: &mut GbaMachine,
    save_bytes: &[u8],
) {
    let mut rom_bytes = build_test_cartridge_rom((OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS - 0x0800_0000 + 4) as usize);

    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    copy_owner_rom_eeprom_helper_bytes(&mut rom_bytes);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(&mut rom_bytes, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);

    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.load_cartridge_save_bytes(save_bytes).unwrap();

    write_word(machine, OWNER_ROM_HELPER_CONFIG_POINTER_ADDRESS, OWNER_ROM_HELPER_CONFIG_ADDRESS);
    write_halfword(machine, OWNER_ROM_HELPER_CONFIG_ADDRESS + 4, 0x0400);
    write_halfword(machine, OWNER_ROM_HELPER_CONFIG_ADDRESS + 6, 0x0300);
    machine
        .memory_map
        .write_u8(OWNER_ROM_HELPER_CONFIG_ADDRESS + 8, 10)
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
}

fn write_eeprom_block_bytes(
    save_bytes: &mut [u8],
    block_index: u16,
    block_bytes: [u8; 8],
) {
    let block_byte_offset = usize::from(block_index) * 8;
    save_bytes[block_byte_offset..block_byte_offset + block_bytes.len()].copy_from_slice(&block_bytes);
}

fn run_owner_rom_eeprom_read_helper(
    machine: &mut GbaMachine,
    block_index: u16,
    destination_address: u32,
) {
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_HELPER_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(0, u32::from(block_index))?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_EEPROM_READ_HELPER_ADDRESS + 4)
        })
        .unwrap();

    let reached_return_sentinel = step_machine_until_current_instruction_address(machine, OWNER_ROM_HELPER_RETURN_SENTINEL_ADDRESS, 4096);
    assert!(reached_return_sentinel);
}

fn copy_owner_rom_eeprom_helper_bytes(rom_bytes: &mut [u8]) {
    let helper_offset = (OWNER_ROM_DMA_HELPER_START_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[helper_offset..helper_offset + OWNER_ROM_HELPER_BYTE_COUNT].copy_from_slice(&OWNER_ROM_EEPROM_HELPER_BYTES);
}

fn copy_owner_rom_eeprom_busy_poll_helper_bytes(rom_bytes: &mut [u8]) {
    let helper_offset = (OWNER_ROM_EEPROM_BUSY_POLL_HELPER_ADDRESS - 0x0800_0000) as usize;
    rom_bytes[helper_offset..helper_offset + OWNER_ROM_EEPROM_BUSY_POLL_HELPER_BYTES.len()].copy_from_slice(&OWNER_ROM_EEPROM_BUSY_POLL_HELPER_BYTES);
}

fn eeprom_write_command_bits(
    block_index: u16,
    address_bit_count: u16,
    block_bytes: [u8; 8],
) -> Vec<u16> {
    let mut command_bits = Vec::with_capacity(2 + usize::from(address_bit_count) + 64 + 1);
    command_bits.extend_from_slice(&[1, 0]);

    for address_bit_index in (0..address_bit_count).rev() {
        command_bits.push(((u32::from(block_index) >> address_bit_index) & 0x1) as u16);
    }

    for block_byte in block_bytes {
        for bit_index in (0..8).rev() {
            command_bits.push(u16::from((block_byte >> bit_index) & 0x1));
        }
    }

    command_bits.push(0);
    command_bits
}

fn eeprom_read_command_bits(
    block_index: u16,
    address_bit_count: u16,
) -> Vec<u16> {
    let mut command_bits = Vec::with_capacity(2 + usize::from(address_bit_count) + 1);
    command_bits.extend_from_slice(&[1, 1]);

    for address_bit_index in (0..address_bit_count).rev() {
        command_bits.push(((u32::from(block_index) >> address_bit_index) & 0x1) as u16);
    }

    command_bits.push(0);
    command_bits
}

fn read_dma_eeprom_response_block_bytes(
    machine: &GbaMachine,
    response_start_address: u32,
) -> [u8; 8] {
    let mut block_bytes = [0; 8];
    let mut response_address = response_start_address + 8;

    for block_byte in &mut block_bytes {
        let mut assembled_byte = 0u8;
        for _bit_index in 0..8 {
            assembled_byte <<= 1;
            assembled_byte |= (read_halfword(machine, response_address) & 0x1) as u8;
            response_address += 2;
        }

        *block_byte = assembled_byte;
    }

    block_bytes
}

fn step_machine_until_current_instruction_address(
    machine: &mut GbaMachine,
    target_instruction_address: u32,
    max_step_count: usize,
) -> bool {
    for _step_index in 0..max_step_count {
        if machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address) {
            return true;
        }

        machine.step(1).unwrap();
    }

    machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address)
}

const OWNER_ROM_EEPROM_HELPER_BYTES: [u8; OWNER_ROM_HELPER_BYTE_COUNT] = [
    0x70, 0xB5, 0x12, 0x04, 0x12, 0x0C, 0x16, 0x4C, 0x23, 0x88, 0x1E, 0x1C, 0x00, 0x23, 0x23, 0x80, 0x14, 0x4D, 0x2C, 0x88, 0x14, 0x4B, 0x1C, 0x40, 0x14, 0x4B,
    0x1B, 0x68, 0xDB, 0x88, 0x1C, 0x43, 0x2C, 0x80, 0x13, 0x4B, 0x18, 0x60, 0x13, 0x48, 0x01, 0x60, 0x13, 0x49, 0x80, 0x20, 0x00, 0x06, 0x02, 0x43, 0x0A, 0x60,
    0x02, 0x31, 0x80, 0x22, 0x12, 0x02, 0x10, 0x1C, 0x09, 0x88, 0x08, 0x40, 0x00, 0x28, 0x07, 0xD0, 0x0D, 0x4A, 0x80, 0x20, 0x00, 0x02, 0x01, 0x1C, 0x10, 0x88,
    0x08, 0x40, 0x00, 0x28, 0xFB, 0xD1, 0x02, 0x48, 0x06, 0x80, 0x70, 0xBC, 0x01, 0xBC, 0x00, 0x47, 0x00, 0x00, 0x08, 0x02, 0x00, 0x04, 0x04, 0x02, 0x00, 0x04,
    0xFF, 0xF8, 0x00, 0x00, 0xD0, 0x1B, 0x00, 0x03, 0xD4, 0x00, 0x00, 0x04, 0xD8, 0x00, 0x00, 0x04, 0xDC, 0x00, 0x00, 0x04, 0xDE, 0x00, 0x00, 0x04, 0x70, 0xB5,
    0xA2, 0xB0, 0x0D, 0x1C, 0x00, 0x04, 0x03, 0x0C, 0x03, 0x48, 0x00, 0x68, 0x80, 0x88, 0x83, 0x42, 0x05, 0xD3, 0x01, 0x48, 0x44, 0xE0, 0xD0, 0x1B, 0x00, 0x03,
    0xFF, 0x80, 0x00, 0x00, 0x22, 0x48, 0x06, 0x1C, 0x00, 0x68, 0x01, 0x7A, 0x48, 0x00, 0x6C, 0x46, 0x02, 0x19, 0x02, 0x32, 0x00, 0x24, 0x8C, 0x42, 0x09, 0xD2,
    0x13, 0x80, 0x02, 0x3A, 0x5B, 0x08, 0x60, 0x1C, 0x00, 0x06, 0x04, 0x0E, 0x30, 0x68, 0x00, 0x7A, 0x84, 0x42, 0xF5, 0xD3, 0x01, 0x20, 0x10, 0x80, 0x02, 0x3A,
    0x10, 0x80, 0xD0, 0x24, 0x24, 0x05, 0x15, 0x48, 0x00, 0x68, 0x02, 0x7A, 0x03, 0x32, 0x68, 0x46, 0x21, 0x1C, 0xFF, 0xF7, 0x8D, 0xFF, 0x20, 0x1C, 0x69, 0x46,
    0x44, 0x22, 0xFF, 0xF7, 0x88, 0xFF, 0x02, 0xAA, 0x06, 0x35, 0x00, 0x24, 0x01, 0x26, 0x00, 0x21, 0x00, 0x23, 0x49, 0x04, 0x10, 0x88, 0x30, 0x40, 0x09, 0x0C,
    0x01, 0x43, 0x02, 0x32, 0x58, 0x1C, 0x00, 0x06, 0x03, 0x0E, 0x0F, 0x2B, 0xF4, 0xD9, 0x29, 0x80, 0x02, 0x3D, 0x60, 0x1C, 0x00, 0x06, 0x04, 0x0E, 0x03, 0x2C,
    0xEB, 0xD9, 0x00, 0x20, 0x22, 0xB0, 0x70, 0xBC, 0x02, 0xBC, 0x08, 0x47, 0x00, 0x00, 0xD0, 0x1B, 0x00, 0x03, 0x00, 0xB5, 0x00, 0x04, 0x00, 0x0C, 0x01, 0x22,
];

const OWNER_ROM_EEPROM_BUSY_POLL_HELPER_BYTES: [u8; 20] = [
    0x03, 0x49, 0x01, 0x23, 0x08, 0x88, 0x18, 0x40, 0x00, 0x28, 0xFB, 0xD0, 0x70, 0x47, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0D,
];
