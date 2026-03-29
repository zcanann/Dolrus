use super::machine_runtime_dma_rewrite_audio_test_support::{AudioDmaDestinationRewriteScenario, AudioDmaRelatchRewriteScenario, AudioDmaRewritePath};

#[test]
fn dma_owned_special_audio_destination_rewrites_refresh_bindings_without_retargeting_the_latched_fifo_destination() {
    let mut scenario = AudioDmaDestinationRewriteScenario::new_for_manual_special_burst(0x0200_0400, 0x0200_0440);

    scenario.rewrite_destination(AudioDmaRewritePath::Word);
    scenario.assert_manual_special_burst_preserves_latched_fifo_destination();
}

#[test]
fn dma_owned_special_audio_destination_lower_halfword_rewrites_refresh_bindings_without_retargeting_the_latched_fifo_destination() {
    let mut scenario = AudioDmaDestinationRewriteScenario::new_for_manual_special_burst(0x0200_1400, 0x0200_1440);

    scenario.rewrite_destination(AudioDmaRewritePath::Halfwords);
    scenario.assert_manual_special_burst_preserves_latched_fifo_destination();
}

#[test]
fn timer_driven_audio_refills_follow_the_rebound_binding_without_retargeting_the_latched_special_fifo_destination() {
    let mut scenario = AudioDmaDestinationRewriteScenario::new_for_timer_driven_refills(0x0200_0500, 0x0200_0540);

    scenario.rewrite_destination(AudioDmaRewritePath::Word);
    scenario.assert_timer_refills_follow_rebound_binding();
}

#[test]
fn timer_driven_audio_refills_follow_the_rebound_binding_after_a_destination_lower_halfword_rewrite_without_retargeting_the_latched_special_fifo_destination() {
    let mut scenario = AudioDmaDestinationRewriteScenario::new_for_timer_driven_refills(0x0200_1500, 0x0200_1540);

    scenario.rewrite_destination(AudioDmaRewritePath::Halfwords);
    scenario.assert_timer_refills_follow_rebound_binding();
}

#[test]
fn timer_driven_audio_refills_target_the_rewritten_fifo_after_a_special_channel_re_latch() {
    let mut scenario = AudioDmaRelatchRewriteScenario::new(0x0200_0600, 0x0200_0640, 0x0200_0680, 0x0200_06C0);

    scenario.rewrite_destination(AudioDmaRewritePath::Word);
    scenario.relatch_special_channel(AudioDmaRewritePath::Word);
    scenario.assert_timer_refills_target_relatched_fifo();
}

#[test]
fn timer_driven_audio_refills_target_the_rewritten_fifo_after_halfword_destination_and_control_rewrites_force_a_special_channel_re_latch() {
    let mut scenario = AudioDmaRelatchRewriteScenario::new(0x0200_1600, 0x0200_1640, 0x0200_1680, 0x0200_16C0);

    scenario.rewrite_destination(AudioDmaRewritePath::Halfwords);
    scenario.relatch_special_channel(AudioDmaRewritePath::Halfwords);
    scenario.assert_timer_refills_target_relatched_fifo();
}
