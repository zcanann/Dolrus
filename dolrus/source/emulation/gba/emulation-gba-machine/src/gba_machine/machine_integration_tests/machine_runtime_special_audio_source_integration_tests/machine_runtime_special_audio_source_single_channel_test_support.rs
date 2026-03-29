use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::{GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferWidth};
use emulation_gba_timers::GbaTimerId;

use super::super::super::GbaMachine;
use super::super::machine_test_support::{
    GBA_IO_START_ADDRESS, assert_no_pending_dma, configure_dma_registers, read_io_halfword, service_dma_owned_mmio_halfword_write,
    service_dma_owned_mmio_word_write, write_word,
};

const ORIGINAL_SOURCE_WORDS: [u32; 8] = [
    0x0403_0201,
    0x0807_0605,
    0x0C0B_0A09,
    0x100F_0E0D,
    0x1413_1211,
    0x1817_1615,
    0x1C1B_1A19,
    0x201F_1E1D,
];
const REWRITTEN_SOURCE_WORDS: [u32; 4] = [0xA4A3_A2A1, 0xA8A7_A6A5, 0xACAB_AAA9, 0xB0AF_AEAD];

pub(super) struct SpecialAudioSourceRewriteScenario {
    machine: GbaMachine,
    dma_channel_id: GbaDmaChannelId,
    original_source_address: u32,
    rewritten_source_address: u32,
    channel_a_destination_address: u32,
    source_register_address: u32,
    count_register_address: u32,
    control_register_address: u32,
}

impl SpecialAudioSourceRewriteScenario {
    pub(super) fn new(
        original_source_address: u32,
        rewritten_source_address: u32,
    ) -> Self {
        let dma_channel_id = GbaDmaChannelId::Dma1;
        let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
        let source_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.source_register_offsets().0);
        let count_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.transfer_unit_count_register_offset());
        let control_register_address = GBA_IO_START_ADDRESS + u32::from(dma_channel_id.control_register_offset());
        let mut machine = GbaMachine::new().unwrap();

        write_word_sequence(&mut machine, original_source_address, &ORIGINAL_SOURCE_WORDS);
        write_word_sequence(&mut machine, rewritten_source_address, &REWRITTEN_SOURCE_WORDS);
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

        Self {
            machine,
            dma_channel_id,
            original_source_address,
            rewritten_source_address,
            channel_a_destination_address,
            source_register_address,
            count_register_address,
            control_register_address,
        }
    }

    pub(super) fn prime_initial_refill(&mut self) {
        let first_refill_outcome = self.machine.step(1).unwrap();

        assert_eq!(first_refill_outcome.special_dma_activation_count(), 1);
        assert_eq!(first_refill_outcome.serviced_dma_transfer_count(), 4);
        self.assert_binding_state(true);
    }

    pub(super) fn stage_source_rewrite_word(
        &mut self,
        source_address: u32,
    ) {
        service_dma_owned_mmio_word_write(&mut self.machine, source_address, self.source_register_address, self.rewritten_source_address);
    }

    pub(super) fn stage_source_rewrite_lower_halfword(
        &mut self,
        source_address: u32,
    ) {
        service_dma_owned_mmio_halfword_write(
            &mut self.machine,
            source_address,
            self.source_register_address,
            self.rewritten_source_address as u16,
        );
    }

    pub(super) fn stage_count_and_control_word_rewrite(
        &mut self,
        source_address: u32,
        transfer_unit_count: u16,
        control_value: u16,
    ) {
        service_dma_owned_mmio_word_write(
            &mut self.machine,
            source_address,
            self.count_register_address,
            u32::from(transfer_unit_count) | (u32::from(control_value) << 16),
        );
    }

    pub(super) fn stage_count_halfword_rewrite(
        &mut self,
        source_address: u32,
        transfer_unit_count: u16,
    ) {
        service_dma_owned_mmio_halfword_write(&mut self.machine, source_address, self.count_register_address, transfer_unit_count);
    }

    pub(super) fn stage_control_halfword_rewrite(
        &mut self,
        source_address: u32,
        control_value: u16,
    ) {
        service_dma_owned_mmio_halfword_write(&mut self.machine, source_address, self.control_register_address, control_value);
    }

    pub(super) fn stage_count_and_control_halfword_rewrite(
        &mut self,
        count_source_address: u32,
        control_source_address: u32,
        transfer_unit_count: u16,
        control_value: u16,
    ) {
        self.stage_count_halfword_rewrite(count_source_address, transfer_unit_count);
        self.stage_control_halfword_rewrite(control_source_address, control_value);
    }

    pub(super) fn assert_source_lower_halfword(
        &self,
        expected_source_address_lower_halfword: u16,
    ) {
        assert_eq!(
            read_io_halfword(&self.machine, self.dma_channel_id.source_register_offsets().0),
            expected_source_address_lower_halfword
        );
    }

    pub(super) fn assert_register_state(
        &self,
        expected_transfer_unit_count: u16,
        expected_control_value: u16,
    ) {
        assert_eq!(
            read_io_halfword(&self.machine, self.dma_channel_id.transfer_unit_count_register_offset()),
            expected_transfer_unit_count
        );
        assert_eq!(
            read_io_halfword(&self.machine, self.dma_channel_id.control_register_offset()),
            expected_control_value
        );
    }

    pub(super) fn assert_binding_state(
        &self,
        channel_a_is_bound: bool,
    ) {
        let expected_channel_a_binding = channel_a_is_bound.then_some(self.dma_channel_id);

        assert_eq!(
            self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
            expected_channel_a_binding
        );
        assert_eq!(self.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);
        assert_no_pending_dma(&self.machine);
    }

    pub(super) fn assert_manual_special_refill_from_original_source_offset(
        &mut self,
        source_address_offset: u32,
    ) {
        self.assert_manual_special_refill(
            self.original_source_address + source_address_offset,
            &ORIGINAL_SOURCE_WORDS[(source_address_offset / 4) as usize..],
        );
    }

    pub(super) fn assert_manual_special_refill_from_rewritten_source_offset(
        &mut self,
        source_address_offset: u32,
    ) {
        self.assert_manual_special_refill(
            self.rewritten_source_address + source_address_offset,
            &REWRITTEN_SOURCE_WORDS[(source_address_offset / 4) as usize..],
        );
    }

    pub(super) fn assert_timer_refills_resume(
        &mut self,
        expected_post_resume_last_output_sample: i8,
    ) {
        let resumed_refill_outcome = self.machine.step(8).unwrap();
        let resumed_refill_channel_a_summary = resumed_refill_outcome
            .audio_step_outcome()
            .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

        assert_eq!(resumed_refill_channel_a_summary.sample_count(), 8);
        assert_eq!(resumed_refill_channel_a_summary.last_output_sample(), 0x05);
        assert_eq!(resumed_refill_channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(3));
        assert!(resumed_refill_channel_a_summary.dma_refill_requested());
        assert!(
            resumed_refill_outcome
                .audio_step_outcome()
                .any_dma_refill_requested()
        );
        assert_eq!(resumed_refill_outcome.special_dma_activation_count(), 1);
        assert_eq!(resumed_refill_outcome.serviced_dma_transfer_count(), 4);
        self.assert_binding_state(true);

        let post_resume_audio_step_outcome = self.machine.step(12).unwrap();
        let post_resume_channel_a_summary = post_resume_audio_step_outcome
            .audio_step_outcome()
            .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

        assert_eq!(post_resume_channel_a_summary.sample_count(), 12);
        assert_eq!(post_resume_channel_a_summary.last_output_sample(), expected_post_resume_last_output_sample);
        assert!(!post_resume_channel_a_summary.dma_refill_requested());
        assert_eq!(post_resume_audio_step_outcome.special_dma_activation_count(), 0);
        assert_eq!(post_resume_audio_step_outcome.serviced_dma_transfer_count(), 0);
        assert_no_pending_dma(&self.machine);
    }

    fn assert_manual_special_refill(
        &mut self,
        expected_source_address: u32,
        expected_words: &[u32],
    ) {
        self.machine
            .memory_map
            .with_io_register_bank(|register_bank| {
                assert!(
                    self.machine.dma_controller.request_special_with_options(
                        register_bank,
                        self.dma_channel_id,
                        GbaDmaActivationOptions::new()
                            .with_destination_address_control_override(GbaDmaAddressControl::Fixed)
                            .with_transfer_unit_count_override(4)
                            .with_transfer_width_override(GbaDmaTransferWidth::Word),
                    )?
                );
                Ok(())
            })
            .unwrap();

        let first_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let second_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let third_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let fourth_transfer_outcome = self.machine.service_next_dma_transfer().unwrap().unwrap();
        let transfer_outcomes = [
            first_transfer_outcome,
            second_transfer_outcome,
            third_transfer_outcome,
            fourth_transfer_outcome,
        ];

        for (transfer_index, transfer_outcome) in transfer_outcomes.iter().enumerate() {
            assert_eq!(transfer_outcome.source_address(), expected_source_address + transfer_index as u32 * 4);
            assert_eq!(transfer_outcome.destination_address(), self.channel_a_destination_address);
            assert_eq!(transfer_outcome.transfer_width(), GbaDmaTransferWidth::Word);
            assert_eq!(transfer_outcome.transferred_value(), expected_words[transfer_index]);
        }
        assert_no_pending_dma(&self.machine);
    }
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
