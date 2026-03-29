use super::machine_runtime_dma_rewrite_mixed_dual_channel_test_support::{MixedDualChannelDmaRewritePath, MixedDualChannelDmaRewriteScenario};

#[test]
fn mixed_dual_channel_destination_rewrites_preserve_independent_live_targets_and_source_latch_state_across_divergent_rebind_paths() {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_manual_special_activations();

    scenario.prime_manual_special_bursts();
    scenario.rewrite_sources_swap_destinations_and_disable_special_mode(MixedDualChannelDmaRewritePath::Word);
    scenario.restore_channel_a_special_binding_and_disable_channel_b(MixedDualChannelDmaRewritePath::Word);
    scenario.restore_channel_b_special_binding(MixedDualChannelDmaRewritePath::Word);
    scenario.assert_rebound_manual_special_bursts();
}

#[test]
fn mixed_dual_channel_destination_rewrites_preserve_independent_live_targets_and_source_latch_state_across_divergent_rebind_paths_when_split_halfword_mmio_writes_stage_the_rebinds()
 {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_manual_special_activations();

    scenario.prime_manual_special_bursts();
    scenario.rewrite_sources_swap_destinations_and_disable_special_mode(MixedDualChannelDmaRewritePath::Halfwords);
    scenario.restore_channel_a_special_binding_and_disable_channel_b(MixedDualChannelDmaRewritePath::Halfwords);
    scenario.restore_channel_b_special_binding(MixedDualChannelDmaRewritePath::Halfwords);
    scenario.assert_rebound_manual_special_bursts();
}

#[test]
fn mixed_dual_channel_timer_driven_refills_send_both_rebound_bursts_into_fifo_a_when_swapped_destinations_and_divergent_relatch_paths_preserve_live_targets() {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_timer_driven_refills();

    scenario.assert_initial_timer_driven_refill();
    scenario.rewrite_sources_swap_destinations_and_disable_special_mode(MixedDualChannelDmaRewritePath::Word);
    scenario.restore_channel_a_special_binding_and_disable_channel_b(MixedDualChannelDmaRewritePath::Word);
    scenario.restore_channel_b_special_binding(MixedDualChannelDmaRewritePath::Word);
    scenario.assert_rebound_timer_driven_refills();
}

#[test]
fn mixed_dual_channel_timer_driven_refills_send_both_rebound_bursts_into_fifo_a_when_split_halfword_mmio_writes_preserve_live_targets() {
    let mut scenario = MixedDualChannelDmaRewriteScenario::new_for_timer_driven_refills();

    scenario.assert_initial_timer_driven_refill();
    scenario.rewrite_sources_swap_destinations_and_disable_special_mode(MixedDualChannelDmaRewritePath::Halfwords);
    scenario.restore_channel_a_special_binding_and_disable_channel_b(MixedDualChannelDmaRewritePath::Halfwords);
    scenario.restore_channel_b_special_binding(MixedDualChannelDmaRewritePath::Halfwords);
    scenario.assert_rebound_timer_driven_refills();
}
