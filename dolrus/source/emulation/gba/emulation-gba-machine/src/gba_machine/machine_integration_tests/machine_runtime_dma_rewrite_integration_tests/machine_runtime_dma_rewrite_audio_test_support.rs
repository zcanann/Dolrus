use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_timers::GbaTimerId;

use super::super::super::GbaMachine;
use super::super::machine_test_support::{
    GBA_IO_START_ADDRESS, assert_no_pending_dma, configure_dma_registers, service_dma_owned_mmio_halfword_write, service_dma_owned_mmio_word_write, write_word,
};

const SOURCE_WORDS: [u32; 4] = [0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00];

#[derive(Clone, Copy)]
pub(super) enum AudioDmaRewritePath {
    Word,
    Halfwords,
}

pub(super) struct AudioDmaDestinationRewriteScenario {
    machine: GbaMachine,
    dma_channel_id: GbaDmaChannelId,
    channel_a_destination_address: u32,
    channel_b_destination_address: u32,
    destination_lower_register_address: u32,
    count_and_control_address: u32,
    control_register_address: u32,
    destination_rewrite_transfer_source_address: u32,
}

pub(super) struct AudioDmaRelatchRewriteScenario {
    destination_rewrite_scenario: AudioDmaDestinationRewriteScenario,
    disable_transfer_source_address: u32,
    enable_transfer_source_address: u32,
}

impl AudioDmaDestinationRewriteScenario {
    pub(super) fn new_for_manual_special_burst(
        source_address: u32,
        destination_rewrite_transfer_source_address: u32,
    ) -> Self {
        let mut machine = GbaMachine::new().unwrap();
        let dma_channel_id = GbaDmaChannelId::Dma1;
        let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
        let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);
        let (destination_lower_register_offset, _) = dma_channel_id.destination_register_offsets();

        write_word(&mut machine, source_address, SOURCE_WORDS[0]);
        configure_dma_registers(&mut machine, dma_channel_id, source_address, channel_a_destination_address, 1, 0xB640);

        let scenario = Self {
            machine,
            dma_channel_id,
            channel_a_destination_address,
            channel_b_destination_address,
            destination_lower_register_address: GBA_IO_START_ADDRESS + u32::from(destination_lower_register_offset),
            count_and_control_address: GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset()),
            control_register_address: GBA_IO_START_ADDRESS + u32::from(dma_channel_id.control_register_offset()),
            destination_rewrite_transfer_source_address,
        };
        scenario.assert_binding_state(Some(dma_channel_id), None);
        scenario
    }

    pub(super) fn new_for_timer_driven_refills(
        source_address: u32,
        destination_rewrite_transfer_source_address: u32,
    ) -> Self {
        Self::new_with_timer_driven_audio(source_address, destination_rewrite_transfer_source_address, None, Some(0x0403_0201))
    }

    fn new_with_timer_driven_audio(
        source_address: u32,
        destination_rewrite_transfer_source_address: u32,
        initial_channel_a_fifo_word: Option<u32>,
        initial_channel_b_fifo_word: Option<u32>,
    ) -> Self {
        let mut scenario = Self::new_for_manual_special_burst(source_address, destination_rewrite_transfer_source_address);

        write_source_words(&mut scenario.machine, source_address);
        scenario
            .machine
            .timer_controller
            .write_reload(GbaTimerId::Timer0, 0xFFFF);
        scenario
            .machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                scenario
                    .machine
                    .audio_controller
                    .write_enable_control(register_bank, 0x0080)?;

                if let Some(channel_a_fifo_word) = initial_channel_a_fifo_word {
                    scenario
                        .machine
                        .audio_controller
                        .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, channel_a_fifo_word)?;
                }

                if let Some(channel_b_fifo_word) = initial_channel_b_fifo_word {
                    scenario
                        .machine
                        .audio_controller
                        .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, channel_b_fifo_word)?;
                }

                scenario
                    .machine
                    .timer_controller
                    .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
            })
            .unwrap();

        scenario
    }

    pub(super) fn rewrite_destination(
        &mut self,
        rewrite_path: AudioDmaRewritePath,
    ) {
        match rewrite_path {
            AudioDmaRewritePath::Word => {
                service_dma_owned_mmio_word_write(
                    &mut self.machine,
                    self.destination_rewrite_transfer_source_address,
                    self.destination_lower_register_address,
                    self.channel_b_destination_address,
                );
            }
            AudioDmaRewritePath::Halfwords => {
                service_dma_owned_mmio_halfword_write(
                    &mut self.machine,
                    self.destination_rewrite_transfer_source_address,
                    self.destination_lower_register_address,
                    self.channel_b_destination_address as u16,
                );
            }
        }

        self.assert_binding_state(None, Some(self.dma_channel_id));
    }

    pub(super) fn assert_manual_special_burst_preserves_latched_fifo_destination(&mut self) {
        self.machine
            .memory_map
            .with_io_register_bank(|register_bank| {
                assert!(
                    self.machine
                        .dma_controller
                        .request_special(register_bank, self.dma_channel_id)?
                );
                Ok(())
            })
            .unwrap();

        let transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();

        assert_eq!(transfer_outcome.channel_id(), self.dma_channel_id);
        assert_eq!(transfer_outcome.destination_address(), self.channel_a_destination_address);
        assert_eq!(transfer_outcome.transferred_value(), SOURCE_WORDS[0]);
        assert_no_pending_dma(&self.machine);
    }

    pub(super) fn assert_timer_refills_follow_rebound_binding(&mut self) {
        let refill_request_outcome = self.machine.step(1).unwrap();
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
        self.assert_binding_state(None, Some(self.dma_channel_id));

        let continued_audio_step_outcome = self.machine.step(4).unwrap();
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
        self.assert_binding_state(None, Some(self.dma_channel_id));
    }

    fn assert_binding_state(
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
}

impl AudioDmaRelatchRewriteScenario {
    pub(super) fn new(
        source_address: u32,
        destination_rewrite_transfer_source_address: u32,
        disable_transfer_source_address: u32,
        enable_transfer_source_address: u32,
    ) -> Self {
        Self {
            destination_rewrite_scenario: AudioDmaDestinationRewriteScenario::new_with_timer_driven_audio(
                source_address,
                destination_rewrite_transfer_source_address,
                Some(0x0403_0201),
                Some(0x1413_1211),
            ),
            disable_transfer_source_address,
            enable_transfer_source_address,
        }
    }

    pub(super) fn rewrite_destination(
        &mut self,
        rewrite_path: AudioDmaRewritePath,
    ) {
        self.destination_rewrite_scenario
            .rewrite_destination(rewrite_path);
    }

    pub(super) fn relatch_special_channel(
        &mut self,
        rewrite_path: AudioDmaRewritePath,
    ) {
        match rewrite_path {
            AudioDmaRewritePath::Word => {
                service_dma_owned_mmio_word_write(
                    &mut self.destination_rewrite_scenario.machine,
                    self.disable_transfer_source_address,
                    self.destination_rewrite_scenario.count_and_control_address,
                    0x3640_0001,
                );
                self.destination_rewrite_scenario
                    .assert_binding_state(None, None);

                service_dma_owned_mmio_word_write(
                    &mut self.destination_rewrite_scenario.machine,
                    self.enable_transfer_source_address,
                    self.destination_rewrite_scenario.count_and_control_address,
                    0xB640_0001,
                );
            }
            AudioDmaRewritePath::Halfwords => {
                service_dma_owned_mmio_halfword_write(
                    &mut self.destination_rewrite_scenario.machine,
                    self.disable_transfer_source_address,
                    self.destination_rewrite_scenario.control_register_address,
                    0x3640,
                );
                self.destination_rewrite_scenario
                    .assert_binding_state(None, None);

                service_dma_owned_mmio_halfword_write(
                    &mut self.destination_rewrite_scenario.machine,
                    self.enable_transfer_source_address,
                    self.destination_rewrite_scenario.control_register_address,
                    0xB640,
                );
            }
        }

        self.destination_rewrite_scenario
            .assert_binding_state(None, Some(self.destination_rewrite_scenario.dma_channel_id));
    }

    pub(super) fn assert_timer_refills_target_relatched_fifo(&mut self) {
        let refill_request_outcome = self.destination_rewrite_scenario.machine.step(1).unwrap();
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
        self.destination_rewrite_scenario
            .assert_binding_state(None, Some(self.destination_rewrite_scenario.dma_channel_id));

        let continued_audio_step_outcome = self.destination_rewrite_scenario.machine.step(4).unwrap();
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
        self.destination_rewrite_scenario
            .assert_binding_state(None, Some(self.destination_rewrite_scenario.dma_channel_id));
    }
}

fn write_source_words(
    machine: &mut GbaMachine,
    source_address: u32,
) {
    for (word_index, word_value) in SOURCE_WORDS.iter().enumerate() {
        write_word(machine, source_address + (word_index as u32 * 4), *word_value);
    }
}
