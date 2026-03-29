use self::machine_runtime_special_audio_control_single_channel_test_support::{CountAndControlRewritePath, SpecialAudioControlRewriteScenario};

mod machine_runtime_special_audio_control_single_channel_test_support;

#[test]
fn special_audio_channels_ignore_dma_owned_count_and_control_rewrites_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_0C00);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0C40 }, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(16);
}

#[test]
fn special_audio_channels_ignore_dma_owned_halfword_count_and_control_rewrites_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1700);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1740,
            control_source_address: 0x0200_1780,
        },
        2,
        0xB200,
    );
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(16);
}

#[test]
fn special_audio_channels_ignore_dma_owned_count_and_control_rewrites_after_disable_and_re_enable() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_0CC0);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0D00 }, 2, 0xB200);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0D40 }, 2, 0x3200);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0D80 }, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(0);
}

#[test]
fn special_audio_channels_ignore_dma_owned_halfword_count_and_control_rewrites_after_disable_and_re_enable() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_17C0);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1800,
            control_source_address: 0x0200_1840,
        },
        2,
        0xB200,
    );
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1880,
            control_source_address: 0x0200_18C0,
        },
        2,
        0x3200,
    );
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1900,
            control_source_address: 0x0200_1940,
        },
        2,
        0xB200,
    );
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(0);
}

#[test]
fn special_audio_channels_stop_participating_in_timer_driven_refills_when_dma_owned_control_rewrites_change_timing_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_0E00);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0E40 }, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.assert_special_request_is_rejected_and_timer_refill_stalls();
}

#[test]
fn special_audio_channels_stop_participating_in_timer_driven_refills_when_dma_owned_halfword_control_rewrites_change_timing_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_19C0);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1A00,
            control_source_address: 0x0200_1A40,
        },
        2,
        0xA640,
    );
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.assert_special_request_is_rejected_and_timer_refill_stalls();
}

#[test]
fn special_audio_channels_remain_unbound_after_dma_owned_control_rewrites_re_enable_non_special_timing() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_0EC0);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0F00 }, 2, 0xA640);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0F40 }, 2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_0F80 }, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.assert_special_request_is_rejected_and_timer_refill_stalls();
}

#[test]
fn special_audio_channels_remain_unbound_after_dma_owned_halfword_control_rewrites_re_enable_non_special_timing() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1A80);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1AC0,
            control_source_address: 0x0200_1B00,
        },
        2,
        0xA640,
    );
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1B40,
            control_source_address: 0x0200_1B80,
        },
        2,
        0x2640,
    );
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(
        CountAndControlRewritePath::Halfwords {
            count_source_address: 0x0200_1BC0,
            control_source_address: 0x0200_1C00,
        },
        2,
        0xA640,
    );
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.assert_special_request_is_rejected_and_timer_refill_stalls();
}

#[test]
fn special_audio_channels_rebind_without_re_latching_when_dma_owned_control_rewrites_restore_special_timing_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1000);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1040 }, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1080 }, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(16);
}

#[test]
fn special_audio_channels_rebind_without_re_latching_when_dma_owned_halfword_control_rewrites_restore_special_timing_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1C40);

    scenario.prime_initial_refill();
    scenario.stage_count_halfword_rewrite(0x0200_1C80, 2);
    scenario.assert_register_state(2, 0xB640);
    scenario.assert_binding_state(true);
    scenario.stage_control_halfword_rewrite(0x0200_1CC0, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_halfword_rewrite(0x0200_1D00, 2);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_control_halfword_rewrite(0x0200_1D40, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(16);
}

#[test]
fn special_audio_channels_rebind_from_a_fresh_latch_when_dma_owned_control_rewrites_restore_special_timing_after_re_enable() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_10C0);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1100 }, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1140 }, 2, 0x2640);
    scenario.assert_register_state(2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1180 }, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(0);
}

#[test]
fn special_audio_channels_rebind_from_a_fresh_latch_when_dma_owned_halfword_control_rewrites_restore_special_timing_after_re_enable() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1D80);

    scenario.prime_initial_refill();
    scenario.stage_count_halfword_rewrite(0x0200_1DC0, 2);
    scenario.assert_register_state(2, 0xB640);
    scenario.assert_binding_state(true);
    scenario.stage_control_halfword_rewrite(0x0200_1E00, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_control_halfword_rewrite(0x0200_1E40, 0x2640);
    scenario.assert_register_state(2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_count_halfword_rewrite(0x0200_1E80, 2);
    scenario.assert_register_state(2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_control_halfword_rewrite(0x0200_1EC0, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_source_offset(0);
}

#[test]
fn timer_driven_refills_resume_without_re_latching_when_dma_owned_control_rewrites_restore_special_timing_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_11C0);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1200 }, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1240 }, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_timer_refills_resume(0x11);
}

#[test]
fn timer_driven_refills_resume_without_re_latching_when_dma_owned_halfword_control_rewrites_restore_special_timing_while_enabled() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1400);

    scenario.prime_initial_refill();
    scenario.stage_count_halfword_rewrite(0x0200_1440, 2);
    scenario.assert_register_state(2, 0xB640);
    scenario.assert_binding_state(true);
    scenario.stage_control_halfword_rewrite(0x0200_1480, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_halfword_rewrite(0x0200_14C0, 2);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_control_halfword_rewrite(0x0200_1500, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_timer_refills_resume(0x11);
}

#[test]
fn timer_driven_refills_resume_from_a_fresh_latch_when_dma_owned_control_rewrites_restore_special_timing_after_re_enable() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1280);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_12C0 }, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1300 }, 2, 0x2640);
    scenario.assert_register_state(2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_rewrite(CountAndControlRewritePath::Word { source_address: 0x0200_1340 }, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_timer_refills_resume(0x01);
}

#[test]
fn timer_driven_refills_resume_from_a_fresh_latch_when_dma_owned_halfword_control_rewrites_restore_special_timing_after_re_enable() {
    let mut scenario = SpecialAudioControlRewriteScenario::new(0x0200_1540);

    scenario.prime_initial_refill();
    scenario.stage_count_halfword_rewrite(0x0200_1580, 2);
    scenario.assert_register_state(2, 0xB640);
    scenario.assert_binding_state(true);
    scenario.stage_control_halfword_rewrite(0x0200_15C0, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_control_halfword_rewrite(0x0200_1600, 0x2640);
    scenario.assert_register_state(2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_count_halfword_rewrite(0x0200_1640, 2);
    scenario.assert_register_state(2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_control_halfword_rewrite(0x0200_1680, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_timer_refills_resume(0x01);
}
