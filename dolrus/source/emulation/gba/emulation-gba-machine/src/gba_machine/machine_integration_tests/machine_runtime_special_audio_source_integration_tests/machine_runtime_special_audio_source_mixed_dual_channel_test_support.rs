use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_timers::GbaTimerId;

use super::super::super::GbaMachine;
use super::super::machine_test_support::{
    GBA_IO_START_ADDRESS, assert_no_pending_dma, configure_dma_registers, service_dma_owned_mmio_halfword_write, service_dma_owned_mmio_word_write, write_word,
};

const CHANNEL_A_ORIGINAL_WORDS: [u32; 8] = [
    0x0403_0201,
    0x0807_0605,
    0x0C0B_0A09,
    0x100F_0E0D,
    0x1413_1211,
    0x1817_1615,
    0x1C1B_1A19,
    0x201F_1E1D,
];
const CHANNEL_A_REWRITTEN_WORDS: [u32; 4] = [0xA4A3_A2A1, 0xA8A7_A6A5, 0xACAB_AAA9, 0xB0AF_AEAD];
const CHANNEL_B_ORIGINAL_WORDS: [u32; 8] = [
    0x4443_4241,
    0x4847_4645,
    0x4C4B_4A49,
    0x504F_4E4D,
    0x5453_5251,
    0x5857_5655,
    0x5C5B_5A59,
    0x605F_5E5D,
];
const CHANNEL_B_REWRITTEN_WORDS: [u32; 4] = [0xC4C3_C2C1, 0xC8C7_C6C5, 0xCCCB_CAC9, 0xD0CF_CECD];

pub(super) struct MixedDualChannelSpecialAudioSourceRewriteScenario {
    machine: GbaMachine,
    channel_a_dma_channel_id: GbaDmaChannelId,
    channel_b_dma_channel_id: GbaDmaChannelId,
    addresses: MixedDualChannelSpecialAudioSourceRewriteAddresses,
}

impl MixedDualChannelSpecialAudioSourceRewriteScenario {
    pub(super) fn new() -> Self {
        let channel_a_dma_channel_id = GbaDmaChannelId::Dma1;
        let channel_b_dma_channel_id = GbaDmaChannelId::Dma2;
        let addresses = MixedDualChannelSpecialAudioSourceRewriteAddresses::new(0x0200_1800, channel_a_dma_channel_id, channel_b_dma_channel_id);
        let mut machine = GbaMachine::new().unwrap();

        seed_source_words(&mut machine, addresses);
        initialize_timer_driven_audio_dma_state(&mut machine);
        configure_dma_registers(
            &mut machine,
            channel_a_dma_channel_id,
            addresses.channel_a_original_source_address,
            addresses.channel_a_destination_address,
            1,
            0xB640,
        );
        configure_dma_registers(
            &mut machine,
            channel_b_dma_channel_id,
            addresses.channel_b_original_source_address,
            addresses.channel_b_destination_address,
            1,
            0xB640,
        );

        Self {
            machine,
            channel_a_dma_channel_id,
            channel_b_dma_channel_id,
            addresses,
        }
    }

    pub(super) fn prime_initial_refill(&mut self) {
        let first_refill_outcome = self.machine.step(1).unwrap();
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
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
            Some(self.channel_a_dma_channel_id)
        );
        assert_eq!(
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
            Some(self.channel_b_dma_channel_id)
        );
        assert_no_pending_dma(&self.machine);
    }

    pub(super) fn rewrite_sources_and_disable_special_mode(&mut self) {
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            self.addresses.channel_a_source_rewrite_transfer_source_address,
            self.addresses.channel_a_source_register_address,
            self.addresses.channel_a_rewritten_source_address,
        );
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            self.addresses.channel_b_source_rewrite_transfer_source_address,
            self.addresses.channel_b_source_register_address,
            self.addresses.channel_b_rewritten_source_address,
        );
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            self.addresses
                .channel_a_rewrite_to_non_special_transfer_source_address,
            self.addresses.channel_a_count_and_control_address,
            0xA640_0002,
        );
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            self.addresses
                .channel_b_rewrite_to_non_special_transfer_source_address,
            self.addresses.channel_b_count_and_control_address,
            0xA640_0002,
        );

        self.assert_both_channels_unbound();
    }

    pub(super) fn rewrite_sources_and_disable_special_mode_with_halfword_writes(&mut self) {
        service_dma_owned_mmio_halfword_write(
            &mut self.machine,
            self.addresses.channel_a_source_rewrite_transfer_source_address,
            self.addresses.channel_a_source_register_address,
            self.addresses.channel_a_rewritten_source_address as u16,
        );
        service_dma_owned_mmio_halfword_write(
            &mut self.machine,
            self.addresses.channel_b_source_rewrite_transfer_source_address,
            self.addresses.channel_b_source_register_address,
            self.addresses.channel_b_rewritten_source_address as u16,
        );
        service_dma_owned_mmio_count_and_control_halfword_writes(
            &mut self.machine,
            self.addresses
                .channel_a_rewrite_to_non_special_transfer_source_address,
            self.addresses.channel_a_count_register_address,
            self.addresses.channel_a_control_register_address,
            2,
            0xA640,
        );
        service_dma_owned_mmio_count_and_control_halfword_writes(
            &mut self.machine,
            self.addresses
                .channel_b_rewrite_to_non_special_transfer_source_address,
            self.addresses.channel_b_count_register_address,
            self.addresses.channel_b_control_register_address,
            2,
            0xA640,
        );

        self.assert_both_channels_unbound();
    }

    pub(super) fn restore_channel_a_special_binding_and_disable_channel_b(&mut self) {
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            self.addresses.channel_a_restore_special_transfer_source_address,
            self.addresses.channel_a_count_and_control_address,
            0xB200_0002,
        );
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            self.addresses.channel_b_disable_transfer_source_address,
            self.addresses.channel_b_count_and_control_address,
            0x2640_0002,
        );

        self.assert_only_channel_a_bound();
    }

    pub(super) fn restore_channel_a_special_binding_and_disable_channel_b_with_halfword_writes(&mut self) {
        service_dma_owned_mmio_count_and_control_halfword_writes(
            &mut self.machine,
            self.addresses.channel_a_restore_special_transfer_source_address,
            self.addresses.channel_a_count_register_address,
            self.addresses.channel_a_control_register_address,
            2,
            0xB200,
        );
        service_dma_owned_mmio_count_and_control_halfword_writes(
            &mut self.machine,
            self.addresses.channel_b_disable_transfer_source_address,
            self.addresses.channel_b_count_register_address,
            self.addresses.channel_b_control_register_address,
            2,
            0x2640,
        );

        self.assert_only_channel_a_bound();
    }

    pub(super) fn restore_channel_b_special_binding(&mut self) {
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            self.addresses.channel_b_restore_special_transfer_source_address,
            self.addresses.channel_b_count_and_control_address,
            0xB200_0002,
        );

        self.assert_both_channels_bound();
    }

    pub(super) fn restore_channel_b_special_binding_with_halfword_writes(&mut self) {
        service_dma_owned_mmio_count_and_control_halfword_writes(
            &mut self.machine,
            self.addresses.channel_b_restore_special_transfer_source_address,
            self.addresses.channel_b_count_register_address,
            self.addresses.channel_b_control_register_address,
            2,
            0xB200,
        );

        self.assert_both_channels_bound();
    }

    pub(super) fn assert_resumed_refill_behavior(&mut self) {
        let resumed_refill_outcome = self.machine.step(8).unwrap();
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
        self.assert_both_channels_bound();

        let post_resume_audio_step_outcome = self.machine.step(12).unwrap();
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
        assert_no_pending_dma(&self.machine);
    }

    fn assert_both_channels_unbound(&self) {
        assert_eq!(self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
        assert_eq!(self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
        assert_no_pending_dma(&self.machine);
    }

    fn assert_only_channel_a_bound(&self) {
        assert_eq!(
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
            Some(self.channel_a_dma_channel_id)
        );
        assert_eq!(self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
        assert_no_pending_dma(&self.machine);
    }

    fn assert_both_channels_bound(&self) {
        assert_eq!(
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
            Some(self.channel_a_dma_channel_id)
        );
        assert_eq!(
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
            Some(self.channel_b_dma_channel_id)
        );
        assert_no_pending_dma(&self.machine);
    }
}

#[derive(Clone, Copy)]
struct MixedDualChannelSpecialAudioSourceRewriteAddresses {
    channel_a_original_source_address: u32,
    channel_a_rewritten_source_address: u32,
    channel_b_original_source_address: u32,
    channel_b_rewritten_source_address: u32,
    channel_a_source_rewrite_transfer_source_address: u32,
    channel_b_source_rewrite_transfer_source_address: u32,
    channel_a_rewrite_to_non_special_transfer_source_address: u32,
    channel_b_rewrite_to_non_special_transfer_source_address: u32,
    channel_a_restore_special_transfer_source_address: u32,
    channel_b_disable_transfer_source_address: u32,
    channel_b_restore_special_transfer_source_address: u32,
    channel_a_destination_address: u32,
    channel_b_destination_address: u32,
    channel_a_source_register_address: u32,
    channel_b_source_register_address: u32,
    channel_a_count_register_address: u32,
    channel_b_count_register_address: u32,
    channel_a_control_register_address: u32,
    channel_b_control_register_address: u32,
    channel_a_count_and_control_address: u32,
    channel_b_count_and_control_address: u32,
}

impl MixedDualChannelSpecialAudioSourceRewriteAddresses {
    fn new(
        base_source_address: u32,
        channel_a_dma_channel_id: GbaDmaChannelId,
        channel_b_dma_channel_id: GbaDmaChannelId,
    ) -> Self {
        let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
        let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);

        Self {
            channel_a_original_source_address: base_source_address,
            channel_a_rewritten_source_address: base_source_address + 0x40,
            channel_b_original_source_address: base_source_address + 0x80,
            channel_b_rewritten_source_address: base_source_address + 0xC0,
            channel_a_source_rewrite_transfer_source_address: base_source_address + 0x100,
            channel_b_source_rewrite_transfer_source_address: base_source_address + 0x140,
            channel_a_rewrite_to_non_special_transfer_source_address: base_source_address + 0x180,
            channel_b_rewrite_to_non_special_transfer_source_address: base_source_address + 0x1C0,
            channel_a_restore_special_transfer_source_address: base_source_address + 0x200,
            channel_b_disable_transfer_source_address: base_source_address + 0x240,
            channel_b_restore_special_transfer_source_address: base_source_address + 0x280,
            channel_a_destination_address,
            channel_b_destination_address,
            channel_a_source_register_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.source_register_offsets().0),
            channel_b_source_register_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.source_register_offsets().0),
            channel_a_count_register_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset()),
            channel_b_count_register_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset()),
            channel_a_control_register_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.control_register_offset()),
            channel_b_control_register_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.control_register_offset()),
            channel_a_count_and_control_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset()),
            channel_b_count_and_control_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset()),
        }
    }
}

fn seed_source_words(
    machine: &mut GbaMachine,
    addresses: MixedDualChannelSpecialAudioSourceRewriteAddresses,
) {
    write_word_sequence(machine, addresses.channel_a_original_source_address, &CHANNEL_A_ORIGINAL_WORDS);
    write_word_sequence(machine, addresses.channel_a_rewritten_source_address, &CHANNEL_A_REWRITTEN_WORDS);
    write_word_sequence(machine, addresses.channel_b_original_source_address, &CHANNEL_B_ORIGINAL_WORDS);
    write_word_sequence(machine, addresses.channel_b_rewritten_source_address, &CHANNEL_B_REWRITTEN_WORDS);
}

fn write_word_sequence(
    machine: &mut GbaMachine,
    start_address: u32,
    words: &[u32],
) {
    for (word_index, word_value) in words.iter().enumerate() {
        write_word(machine, start_address + (word_index as u32 * 4), *word_value);
    }
}

fn initialize_timer_driven_audio_dma_state(machine: &mut GbaMachine) {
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
}

fn service_dma_owned_mmio_count_and_control_halfword_writes(
    machine: &mut GbaMachine,
    source_address: u32,
    count_register_address: u32,
    control_register_address: u32,
    transfer_unit_count: u16,
    control_value: u16,
) {
    service_dma_owned_mmio_halfword_write(machine, source_address, count_register_address, transfer_unit_count);
    service_dma_owned_mmio_halfword_write(machine, source_address, control_register_address, control_value);
}
