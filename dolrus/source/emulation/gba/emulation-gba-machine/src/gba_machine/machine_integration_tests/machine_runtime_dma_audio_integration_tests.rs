use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferWidth};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, assert_no_pending_dma, configure_dma_channel, configure_dma_registers,
    initialize_arm7tdmi_instruction_execution, read_halfword, read_io_halfword, step_machine_until_executed_arm7tdmi_instruction_count, write_halfword,
    write_word,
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
fn special_audio_channels_ignore_dma_owned_transfer_count_rewrites_while_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0A40;
    let rewrite_transfer_source_address = 0x0200_0A80;
    let rewritten_transfer_unit_count = 2u16;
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
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(&mut machine, rewrite_transfer_source_address, dma_count_and_control_address, 0xB640_0002);
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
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

    assert_eq!(first_continued_transfer_outcome.source_address(), source_address + 16);
    assert_eq!(first_continued_transfer_outcome.destination_address(), channel_a_destination_address);
    assert_eq!(first_continued_transfer_outcome.transferred_value(), 0x1413_1211);
    assert_eq!(second_continued_transfer_outcome.source_address(), source_address + 20);
    assert_eq!(third_continued_transfer_outcome.source_address(), source_address + 24);
    assert_eq!(fourth_continued_transfer_outcome.source_address(), source_address + 28);
    assert_eq!(fourth_continued_transfer_outcome.transferred_value(), 0x201F_1E1D);
    assert_no_pending_dma(&machine);
}

#[test]
fn special_audio_channels_ignore_dma_owned_transfer_count_rewrites_after_disable_and_re_enable() {
    let mut machine = GbaMachine::new().unwrap();
    let dma_channel_id = GbaDmaChannelId::Dma1;
    let source_address = 0x0200_0B00;
    let rewrite_transfer_source_address = 0x0200_0B40;
    let disable_transfer_source_address = 0x0200_0B80;
    let enable_transfer_source_address = 0x0200_0BC0;
    let rewritten_transfer_unit_count = 2u16;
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
    assert_no_pending_dma(&machine);

    service_dma_owned_mmio_word_write(&mut machine, rewrite_transfer_source_address, dma_count_and_control_address, 0xB640_0002);
    service_dma_owned_mmio_word_write(&mut machine, disable_transfer_source_address, dma_count_and_control_address, 0x3640_0002);
    service_dma_owned_mmio_word_write(&mut machine, enable_transfer_source_address, dma_count_and_control_address, 0xB640_0002);
    assert_eq!(
        read_io_halfword(&machine, dma_channel_id.transfer_unit_count_register_offset()),
        rewritten_transfer_unit_count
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

fn service_dma_owned_mmio_word_write(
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
