use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferWidth};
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

#[derive(Clone, Copy)]
pub(super) enum MixedDualChannelDmaRewritePath {
    Word,
    Halfwords,
}

pub(super) struct MixedDualChannelDmaRewriteScenario {
    machine: GbaMachine,
    channel_a_dma_channel_id: GbaDmaChannelId,
    channel_b_dma_channel_id: GbaDmaChannelId,
    channel_a_destination_address: u32,
    channel_a_original_source_address: u32,
    channel_b_rewritten_source_address: u32,
    rewrite_addresses: MixedDualChannelDmaRewriteAddresses,
}

impl MixedDualChannelDmaRewriteScenario {
    pub(super) fn new_for_manual_special_activations() -> Self {
        Self::new(0x0200_1B00, false)
    }

    pub(super) fn new_for_timer_driven_refills() -> Self {
        Self::new(0x0200_1E40, true)
    }

    pub(super) fn prime_manual_special_bursts(&mut self) {
        self.request_fixed_word_special_bursts();

        for _transfer_index in 0..8 {
            self.machine.service_next_dma_transfer().unwrap().unwrap();
        }

        assert_no_pending_dma(&self.machine);
    }

    pub(super) fn request_fixed_word_special_bursts(&mut self) {
        let channel_a_dma_channel_id = self.channel_a_dma_channel_id;
        let channel_b_dma_channel_id = self.channel_b_dma_channel_id;

        self.machine
            .memory_map
            .with_io_register_bank(|register_bank| {
                assert!(self.machine.dma_controller.request_special_with_options(
                    register_bank,
                    channel_a_dma_channel_id,
                    four_word_special_activation_options(),
                )?);
                assert!(self.machine.dma_controller.request_special_with_options(
                    register_bank,
                    channel_b_dma_channel_id,
                    four_word_special_activation_options(),
                )?);
                Ok(())
            })
            .unwrap();
    }

    pub(super) fn assert_initial_timer_driven_refill(&mut self) {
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
        self.assert_audio_dma_bindings(Some(self.channel_a_dma_channel_id), Some(self.channel_b_dma_channel_id));
    }

    pub(super) fn rewrite_sources_swap_destinations_and_disable_special_mode(
        &mut self,
        rewrite_path: MixedDualChannelDmaRewritePath,
    ) {
        let rewrite_addresses = self.rewrite_addresses;

        match rewrite_path {
            MixedDualChannelDmaRewritePath::Word => {
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_a_source_rewrite_transfer_source_address,
                    rewrite_addresses.channel_a_source_register_address,
                    rewrite_addresses.channel_a_rewritten_source_address,
                );
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_b_source_rewrite_transfer_source_address,
                    rewrite_addresses.channel_b_source_register_address,
                    rewrite_addresses.channel_b_rewritten_source_address,
                );
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_a_destination_rewrite_transfer_source_address,
                    rewrite_addresses.channel_a_destination_register_address,
                    rewrite_addresses.channel_b_destination_address,
                );
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_b_destination_rewrite_transfer_source_address,
                    rewrite_addresses.channel_b_destination_register_address,
                    rewrite_addresses.channel_a_destination_address,
                );
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_a_rewrite_to_non_special_transfer_source_address,
                    rewrite_addresses.channel_a_count_and_control_address,
                    0xA640_0002,
                );
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_b_rewrite_to_non_special_transfer_source_address,
                    rewrite_addresses.channel_b_count_and_control_address,
                    0xA640_0002,
                );
            }
            MixedDualChannelDmaRewritePath::Halfwords => {
                service_dma_owned_mmio_halfword_write(
                    &mut self.machine,
                    rewrite_addresses.channel_a_source_rewrite_transfer_source_address,
                    rewrite_addresses.channel_a_source_register_address,
                    rewrite_addresses.channel_a_rewritten_source_address as u16,
                );
                service_dma_owned_mmio_halfword_write(
                    &mut self.machine,
                    rewrite_addresses.channel_b_source_rewrite_transfer_source_address,
                    rewrite_addresses.channel_b_source_register_address,
                    rewrite_addresses.channel_b_rewritten_source_address as u16,
                );
                service_dma_owned_mmio_halfword_write(
                    &mut self.machine,
                    rewrite_addresses.channel_a_destination_rewrite_transfer_source_address,
                    rewrite_addresses.channel_a_destination_register_address,
                    rewrite_addresses.channel_b_destination_address as u16,
                );
                service_dma_owned_mmio_halfword_write(
                    &mut self.machine,
                    rewrite_addresses.channel_b_destination_rewrite_transfer_source_address,
                    rewrite_addresses.channel_b_destination_register_address,
                    rewrite_addresses.channel_a_destination_address as u16,
                );
                service_dma_owned_mmio_count_and_control_halfword_writes(
                    &mut self.machine,
                    rewrite_addresses.channel_a_rewrite_to_non_special_transfer_source_address,
                    rewrite_addresses.channel_a_count_register_address,
                    rewrite_addresses.channel_a_control_register_address,
                    2,
                    0xA640,
                );
                service_dma_owned_mmio_count_and_control_halfword_writes(
                    &mut self.machine,
                    rewrite_addresses.channel_b_rewrite_to_non_special_transfer_source_address,
                    rewrite_addresses.channel_b_count_register_address,
                    rewrite_addresses.channel_b_control_register_address,
                    2,
                    0xA640,
                );
            }
        }

        self.assert_audio_dma_bindings(None, None);
    }

    pub(super) fn restore_channel_a_special_binding_and_disable_channel_b(
        &mut self,
        rewrite_path: MixedDualChannelDmaRewritePath,
    ) {
        let rewrite_addresses = self.rewrite_addresses;

        match rewrite_path {
            MixedDualChannelDmaRewritePath::Word => {
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_a_restore_special_transfer_source_address,
                    rewrite_addresses.channel_a_count_and_control_address,
                    0xB200_0002,
                );
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_b_disable_transfer_source_address,
                    rewrite_addresses.channel_b_count_and_control_address,
                    0x2640_0002,
                );
            }
            MixedDualChannelDmaRewritePath::Halfwords => {
                service_dma_owned_mmio_count_and_control_halfword_writes(
                    &mut self.machine,
                    rewrite_addresses.channel_a_restore_special_transfer_source_address,
                    rewrite_addresses.channel_a_count_register_address,
                    rewrite_addresses.channel_a_control_register_address,
                    2,
                    0xB200,
                );
                service_dma_owned_mmio_count_and_control_halfword_writes(
                    &mut self.machine,
                    rewrite_addresses.channel_b_disable_transfer_source_address,
                    rewrite_addresses.channel_b_count_register_address,
                    rewrite_addresses.channel_b_control_register_address,
                    2,
                    0x2640,
                );
            }
        }

        self.assert_audio_dma_bindings(None, Some(self.channel_a_dma_channel_id));
    }

    pub(super) fn restore_channel_b_special_binding(
        &mut self,
        rewrite_path: MixedDualChannelDmaRewritePath,
    ) {
        let rewrite_addresses = self.rewrite_addresses;

        match rewrite_path {
            MixedDualChannelDmaRewritePath::Word => {
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    rewrite_addresses.channel_b_restore_special_transfer_source_address,
                    rewrite_addresses.channel_b_count_and_control_address,
                    0xB200_0002,
                );
            }
            MixedDualChannelDmaRewritePath::Halfwords => {
                service_dma_owned_mmio_count_and_control_halfword_writes(
                    &mut self.machine,
                    rewrite_addresses.channel_b_restore_special_transfer_source_address,
                    rewrite_addresses.channel_b_count_register_address,
                    rewrite_addresses.channel_b_control_register_address,
                    2,
                    0xB200,
                );
            }
        }

        self.assert_audio_dma_bindings(Some(self.channel_b_dma_channel_id), Some(self.channel_a_dma_channel_id));
    }

    pub(super) fn assert_rebound_manual_special_bursts(&mut self) {
        self.request_fixed_word_special_bursts();

        let first_channel_a_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let second_channel_a_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let third_channel_a_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let fourth_channel_a_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let first_channel_b_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let second_channel_b_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let third_channel_b_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let fourth_channel_b_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();

        assert_eq!(first_channel_a_transfer_outcome.channel_id(), self.channel_a_dma_channel_id);
        assert_eq!(first_channel_a_transfer_outcome.source_address(), self.channel_a_original_source_address + 16);
        assert_eq!(first_channel_a_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(first_channel_a_transfer_outcome.transferred_value(), 0x1413_1211);
        assert_eq!(second_channel_a_transfer_outcome.source_address(), self.channel_a_original_source_address + 20);
        assert_eq!(second_channel_a_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(third_channel_a_transfer_outcome.source_address(), self.channel_a_original_source_address + 24);
        assert_eq!(third_channel_a_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(fourth_channel_a_transfer_outcome.source_address(), self.channel_a_original_source_address + 28);
        assert_eq!(fourth_channel_a_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(fourth_channel_a_transfer_outcome.transferred_value(), 0x201F_1E1D);

        assert_eq!(first_channel_b_transfer_outcome.channel_id(), self.channel_b_dma_channel_id);
        assert_eq!(first_channel_b_transfer_outcome.source_address(), self.channel_b_rewritten_source_address);
        assert_eq!(first_channel_b_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(first_channel_b_transfer_outcome.transferred_value(), 0xC4C3_C2C1);
        assert_eq!(second_channel_b_transfer_outcome.source_address(), self.channel_b_rewritten_source_address + 4);
        assert_eq!(second_channel_b_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(third_channel_b_transfer_outcome.source_address(), self.channel_b_rewritten_source_address + 8);
        assert_eq!(third_channel_b_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(fourth_channel_b_transfer_outcome.source_address(), self.channel_b_rewritten_source_address + 12);
        assert_eq!(fourth_channel_b_transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(fourth_channel_b_transfer_outcome.transferred_value(), 0xD0CF_CECD);
        assert_no_pending_dma(&self.machine);
    }

    pub(super) fn assert_rebound_timer_driven_refills(&mut self) {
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
        self.assert_audio_dma_bindings(Some(self.channel_b_dma_channel_id), Some(self.channel_a_dma_channel_id));

        let post_resume_audio_step_outcome = self.machine.step(8).unwrap();
        let post_resume_channel_a_summary = post_resume_audio_step_outcome
            .audio_step_outcome()
            .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
        let post_resume_channel_b_summary = post_resume_audio_step_outcome
            .audio_step_outcome()
            .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

        assert_eq!(post_resume_channel_a_summary.sample_count(), 8);
        assert_eq!(post_resume_channel_a_summary.last_output_sample(), 0xCDu8 as i8);
        assert_eq!(post_resume_channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(7));
        assert!(post_resume_channel_a_summary.dma_refill_requested());
        assert_eq!(post_resume_channel_b_summary.sample_count(), 8);
        assert_eq!(post_resume_channel_b_summary.last_output_sample(), 0x4D);
        assert_eq!(post_resume_channel_b_summary.first_dma_refill_post_trigger_cycle_count(), Some(7));
        assert!(post_resume_channel_b_summary.dma_refill_requested());
        assert!(
            post_resume_audio_step_outcome
                .audio_step_outcome()
                .any_dma_refill_requested()
        );
        assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 2);
        assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 8);
        self.assert_audio_dma_bindings(Some(self.channel_b_dma_channel_id), Some(self.channel_a_dma_channel_id));
    }

    fn assert_audio_dma_bindings(
        &self,
        expected_channel_a_binding: Option<GbaDmaChannelId>,
        expected_channel_b_binding: Option<GbaDmaChannelId>,
    ) {
        assert_eq!(
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
            expected_channel_a_binding
        );
        assert_eq!(
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
            expected_channel_b_binding
        );
        assert_no_pending_dma(&self.machine);
    }

    fn new(
        base_source_address: u32,
        initialize_timer_driven_audio: bool,
    ) -> Self {
        let channel_a_dma_channel_id = GbaDmaChannelId::Dma1;
        let channel_b_dma_channel_id = GbaDmaChannelId::Dma2;
        let rewrite_addresses = MixedDualChannelDmaRewriteAddresses::new(base_source_address, channel_a_dma_channel_id, channel_b_dma_channel_id);
        let mut machine = GbaMachine::new().unwrap();

        seed_rewrite_source_words(&mut machine, rewrite_addresses);
        if initialize_timer_driven_audio {
            initialize_timer_driven_audio_dma_state(&mut machine);
        }
        configure_dma_registers(
            &mut machine,
            channel_a_dma_channel_id,
            rewrite_addresses.channel_a_original_source_address,
            rewrite_addresses.channel_a_destination_address,
            1,
            0xB640,
        );
        configure_dma_registers(
            &mut machine,
            channel_b_dma_channel_id,
            rewrite_addresses.channel_b_original_source_address,
            rewrite_addresses.channel_b_destination_address,
            1,
            0xB640,
        );

        Self {
            machine,
            channel_a_dma_channel_id,
            channel_b_dma_channel_id,
            channel_a_destination_address: rewrite_addresses.channel_a_destination_address,
            channel_a_original_source_address: rewrite_addresses.channel_a_original_source_address,
            channel_b_rewritten_source_address: rewrite_addresses.channel_b_rewritten_source_address,
            rewrite_addresses,
        }
    }
}

#[derive(Clone, Copy)]
struct MixedDualChannelDmaRewriteAddresses {
    channel_a_original_source_address: u32,
    channel_a_rewritten_source_address: u32,
    channel_b_original_source_address: u32,
    channel_b_rewritten_source_address: u32,
    channel_a_source_rewrite_transfer_source_address: u32,
    channel_b_source_rewrite_transfer_source_address: u32,
    channel_a_destination_rewrite_transfer_source_address: u32,
    channel_b_destination_rewrite_transfer_source_address: u32,
    channel_a_rewrite_to_non_special_transfer_source_address: u32,
    channel_b_rewrite_to_non_special_transfer_source_address: u32,
    channel_a_restore_special_transfer_source_address: u32,
    channel_b_disable_transfer_source_address: u32,
    channel_b_restore_special_transfer_source_address: u32,
    channel_a_destination_address: u32,
    channel_b_destination_address: u32,
    channel_a_source_register_address: u32,
    channel_b_source_register_address: u32,
    channel_a_destination_register_address: u32,
    channel_b_destination_register_address: u32,
    channel_a_count_register_address: u32,
    channel_b_count_register_address: u32,
    channel_a_control_register_address: u32,
    channel_b_control_register_address: u32,
    channel_a_count_and_control_address: u32,
    channel_b_count_and_control_address: u32,
}

impl MixedDualChannelDmaRewriteAddresses {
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
            channel_a_destination_rewrite_transfer_source_address: base_source_address + 0x180,
            channel_b_destination_rewrite_transfer_source_address: base_source_address + 0x1C0,
            channel_a_rewrite_to_non_special_transfer_source_address: base_source_address + 0x200,
            channel_b_rewrite_to_non_special_transfer_source_address: base_source_address + 0x240,
            channel_a_restore_special_transfer_source_address: base_source_address + 0x280,
            channel_b_disable_transfer_source_address: base_source_address + 0x2C0,
            channel_b_restore_special_transfer_source_address: base_source_address + 0x300,
            channel_a_destination_address,
            channel_b_destination_address,
            channel_a_source_register_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.source_register_offsets().0),
            channel_b_source_register_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.source_register_offsets().0),
            channel_a_destination_register_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.destination_register_offsets().0),
            channel_b_destination_register_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.destination_register_offsets().0),
            channel_a_count_register_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset()),
            channel_b_count_register_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset()),
            channel_a_control_register_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.control_register_offset()),
            channel_b_control_register_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.control_register_offset()),
            channel_a_count_and_control_address: GBA_IO_START_ADDRESS + u32::from(channel_a_dma_channel_id.transfer_unit_count_register_offset()),
            channel_b_count_and_control_address: GBA_IO_START_ADDRESS + u32::from(channel_b_dma_channel_id.transfer_unit_count_register_offset()),
        }
    }
}

fn seed_rewrite_source_words(
    machine: &mut GbaMachine,
    rewrite_addresses: MixedDualChannelDmaRewriteAddresses,
) {
    write_word_sequence(machine, rewrite_addresses.channel_a_original_source_address, &CHANNEL_A_ORIGINAL_WORDS);
    write_word_sequence(machine, rewrite_addresses.channel_a_rewritten_source_address, &CHANNEL_A_REWRITTEN_WORDS);
    write_word_sequence(machine, rewrite_addresses.channel_b_original_source_address, &CHANNEL_B_ORIGINAL_WORDS);
    write_word_sequence(machine, rewrite_addresses.channel_b_rewritten_source_address, &CHANNEL_B_REWRITTEN_WORDS);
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

fn four_word_special_activation_options() -> GbaDmaActivationOptions {
    GbaDmaActivationOptions::new()
        .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
        .with_transfer_unit_count_override(4)
        .with_transfer_width_override(GbaDmaTransferWidth::Word)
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
