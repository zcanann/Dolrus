use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};
use emulation_gba_timers::GbaTimerId;

use crate::GbaMachine;

use super::super::machine_test_support::{GBA_IO_START_ADDRESS, configure_dma_registers, write_word};
use super::POST_EVENT_EDGE_CYCLE_COUNT;

#[test]
fn audio_dma_completion_irqs_consume_cycles_that_remain_after_the_timer_trigger_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_0080, 0x1122_3344);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0080, 0x0400_00A0, 1, 0xF640);

    let step_outcome = machine.step(1 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.special_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn audio_dma_completion_irqs_consume_cycles_that_remain_after_a_later_timer_trigger_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_00A0, 0x1122_3344);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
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
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_00A0, 0x0400_00A0, 1, 0xF640);

    let step_outcome = machine.step(5).unwrap();

    assert_eq!(step_outcome.special_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn simultaneous_audio_dma_completion_irqs_consume_cycles_that_remain_after_the_earliest_dual_channel_trigger_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    let enabled_interrupts = GbaDmaChannelId::Dma1.interrupt_kind().bit_mask() | GbaDmaChannelId::Dma2.interrupt_kind().bit_mask();
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);

    write_word(&mut machine, 0x0200_00C0, 0x1111_1111);
    write_word(&mut machine, 0x0200_00C4, 0x1212_1212);
    write_word(&mut machine, 0x0200_00C8, 0x1313_1313);
    write_word(&mut machine, 0x0200_00CC, 0x1414_1414);
    write_word(&mut machine, 0x0200_0100, 0x5151_5151);
    write_word(&mut machine, 0x0200_0104, 0x5252_5252);
    write_word(&mut machine, 0x0200_0108, 0x5353_5353);
    write_word(&mut machine, 0x0200_010C, 0x5454_5454);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupts)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_direct_sound_control(register_bank, 0x4000)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x4443_4241)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x4847_4645)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x4C4B_4A49)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x504F_4E4D)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x0080)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_00C0, channel_a_destination_address, 1, 0xF640);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma2, 0x0200_0100, channel_b_destination_address, 1, 0xF640);

    let step_outcome = machine.step(5).unwrap();
    let channel_a_summary = step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let channel_b_summary = step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(channel_a_summary.sample_count(), 5);
    assert_eq!(channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(4));
    assert!(channel_a_summary.dma_refill_requested());
    assert_eq!(channel_b_summary.sample_count(), 2);
    assert_eq!(channel_b_summary.first_dma_refill_post_trigger_cycle_count(), Some(1));
    assert!(channel_b_summary.dma_refill_requested());
    assert!(step_outcome.audio_step_outcome().any_dma_refill_requested());
    assert_eq!(step_outcome.special_dma_activation_count(), 2);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 8);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), enabled_interrupts);
            Ok(())
        })
        .unwrap();
}
