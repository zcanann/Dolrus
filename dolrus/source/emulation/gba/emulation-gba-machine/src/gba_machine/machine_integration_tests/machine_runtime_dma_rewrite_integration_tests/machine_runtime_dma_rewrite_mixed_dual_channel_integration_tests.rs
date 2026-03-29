use emulation_gba_audio::GbaAudioDirectSoundChannelId;

use super::super::machine_test_support::assert_no_pending_dma;
use super::machine_runtime_dma_rewrite_mixed_dual_channel_test_support::MixedDualChannelDmaRewriteScenario;

#[test]
fn mixed_dual_channel_destination_rewrites_preserve_independent_live_targets_and_source_latch_state_across_divergent_rebind_paths() {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_manual_special_activations();

    scenario.prime_manual_special_bursts();
    scenario.rewrite_sources_swap_destinations_and_disable_special_mode();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    scenario.restore_channel_a_special_binding_and_disable_channel_b();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    scenario.restore_channel_b_special_binding();

    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    scenario.request_fixed_word_special_bursts();

    let first_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let second_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let third_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let first_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let second_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let third_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_channel_a_transfer_outcome.channel_id(), scenario.channel_a_dma_channel_id);
    assert_eq!(
        first_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 16
    );
    assert_eq!(first_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(first_channel_a_transfer_outcome.transferred_value(), 0x1413_1211);
    assert_eq!(
        second_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 20
    );
    assert_eq!(second_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        third_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 24
    );
    assert_eq!(third_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        fourth_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 28
    );
    assert_eq!(fourth_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(fourth_channel_a_transfer_outcome.transferred_value(), 0x201F_1E1D);

    assert_eq!(first_channel_b_transfer_outcome.channel_id(), scenario.channel_b_dma_channel_id);
    assert_eq!(first_channel_b_transfer_outcome.source_address(), scenario.channel_b_rewritten_source_address);
    assert_eq!(first_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(first_channel_b_transfer_outcome.transferred_value(), 0xC4C3_C2C1);
    assert_eq!(
        second_channel_b_transfer_outcome.source_address(),
        scenario.channel_b_rewritten_source_address + 4
    );
    assert_eq!(second_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        third_channel_b_transfer_outcome.source_address(),
        scenario.channel_b_rewritten_source_address + 8
    );
    assert_eq!(third_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        fourth_channel_b_transfer_outcome.source_address(),
        scenario.channel_b_rewritten_source_address + 12
    );
    assert_eq!(fourth_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(fourth_channel_b_transfer_outcome.transferred_value(), 0xD0CF_CECD);
    assert_no_pending_dma(&scenario.machine);
}

#[test]
fn mixed_dual_channel_destination_rewrites_preserve_independent_live_targets_and_source_latch_state_across_divergent_rebind_paths_when_split_halfword_mmio_writes_stage_the_rebinds()
 {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_manual_special_activations();

    scenario.prime_manual_special_bursts();
    scenario.rewrite_sources_swap_destinations_and_disable_special_mode_with_halfword_writes();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    scenario.restore_channel_a_special_binding_and_disable_channel_b_with_halfword_writes();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    scenario.restore_channel_b_special_binding_with_halfword_writes();

    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    scenario.request_fixed_word_special_bursts();

    let first_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let second_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let third_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_channel_a_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let first_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let second_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let third_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();
    let fourth_channel_b_transfer_outcome = scenario.machine.service_next_dma_transfer().unwrap().unwrap();

    assert_eq!(first_channel_a_transfer_outcome.channel_id(), scenario.channel_a_dma_channel_id);
    assert_eq!(
        first_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 16
    );
    assert_eq!(first_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(first_channel_a_transfer_outcome.transferred_value(), 0x1413_1211);
    assert_eq!(
        second_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 20
    );
    assert_eq!(second_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        third_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 24
    );
    assert_eq!(third_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        fourth_channel_a_transfer_outcome.source_address(),
        scenario.channel_a_original_source_address + 28
    );
    assert_eq!(fourth_channel_a_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(fourth_channel_a_transfer_outcome.transferred_value(), 0x201F_1E1D);

    assert_eq!(first_channel_b_transfer_outcome.channel_id(), scenario.channel_b_dma_channel_id);
    assert_eq!(first_channel_b_transfer_outcome.source_address(), scenario.channel_b_rewritten_source_address);
    assert_eq!(first_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(first_channel_b_transfer_outcome.transferred_value(), 0xC4C3_C2C1);
    assert_eq!(
        second_channel_b_transfer_outcome.source_address(),
        scenario.channel_b_rewritten_source_address + 4
    );
    assert_eq!(second_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        third_channel_b_transfer_outcome.source_address(),
        scenario.channel_b_rewritten_source_address + 8
    );
    assert_eq!(third_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(
        fourth_channel_b_transfer_outcome.source_address(),
        scenario.channel_b_rewritten_source_address + 12
    );
    assert_eq!(fourth_channel_b_transfer_outcome.destination_address(), scenario.channel_a_destination_address);
    assert_eq!(fourth_channel_b_transfer_outcome.transferred_value(), 0xD0CF_CECD);
    assert_no_pending_dma(&scenario.machine);
}

#[test]
fn mixed_dual_channel_timer_driven_refills_send_both_rebound_bursts_into_fifo_a_when_swapped_destinations_and_divergent_relatch_paths_preserve_live_targets() {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_timer_driven_refills();

    let first_refill_outcome = scenario.machine.step(1).unwrap();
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
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_a_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_no_pending_dma(&scenario.machine);

    scenario.rewrite_sources_swap_destinations_and_disable_special_mode();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    scenario.restore_channel_a_special_binding_and_disable_channel_b();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    scenario.restore_channel_b_special_binding();

    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    let resumed_refill_outcome = scenario.machine.step(8).unwrap();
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
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&scenario.machine);

    let post_resume_audio_step_outcome = scenario.machine.step(8).unwrap();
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
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&scenario.machine);
}

#[test]
fn mixed_dual_channel_timer_driven_refills_send_both_rebound_bursts_into_fifo_a_when_split_halfword_mmio_writes_preserve_live_targets() {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_timer_driven_refills();

    let first_refill_outcome = scenario.machine.step(1).unwrap();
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
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_a_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_no_pending_dma(&scenario.machine);

    scenario.rewrite_sources_swap_destinations_and_disable_special_mode_with_halfword_writes();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()], None);

    scenario.restore_channel_a_special_binding_and_disable_channel_b_with_halfword_writes();

    assert_eq!(scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()], None);
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    scenario.restore_channel_b_special_binding_with_halfword_writes();

    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );

    let resumed_refill_outcome = scenario.machine.step(8).unwrap();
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
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&scenario.machine);

    let post_resume_audio_step_outcome = scenario.machine.step(8).unwrap();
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
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelA.index()],
        Some(scenario.channel_b_dma_channel_id)
    );
    assert_eq!(
        scenario.machine.audio_dma_bindings[GbaAudioDirectSoundChannelId::ChannelB.index()],
        Some(scenario.channel_a_dma_channel_id)
    );
    assert_no_pending_dma(&scenario.machine);
}
