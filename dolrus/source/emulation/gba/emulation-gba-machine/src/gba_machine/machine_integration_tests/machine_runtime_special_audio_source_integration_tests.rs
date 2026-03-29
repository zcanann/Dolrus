use self::machine_runtime_special_audio_source_mixed_dual_channel_test_support::MixedDualChannelSpecialAudioSourceRewriteScenario;
use self::machine_runtime_special_audio_source_single_channel_test_support::SpecialAudioSourceRewriteScenario;

mod machine_runtime_special_audio_source_mixed_dual_channel_test_support;
mod machine_runtime_special_audio_source_single_channel_test_support;

#[test]
fn special_audio_channels_restart_from_the_programmed_source_after_disable_and_re_enable() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_0700, 0x0200_0740);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_word_rewrite(0x0200_0740, 1, 0x3640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_word_rewrite(0x0200_0780, 1, 0xB640);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_original_source_offset(0);
}

#[test]
fn special_audio_channels_keep_the_latched_source_cursor_after_a_dma_owned_source_rewrite_while_enabled() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_0800, 0x0200_0840);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_word(0x0200_0880);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_original_source_offset(16);
}

#[test]
fn special_audio_channels_keep_the_latched_source_cursor_after_a_dma_owned_halfword_source_rewrite_while_enabled() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_0A40, 0x0200_0A80);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_lower_halfword(0x0200_0AC0);
    scenario.assert_source_lower_halfword(0x0A80);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_original_source_offset(16);
}

#[test]
fn special_audio_channels_restart_from_the_rewritten_source_after_a_dma_owned_source_rewrite_and_re_enable() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_0900, 0x0200_0940);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_word(0x0200_0980);
    scenario.stage_count_and_control_word_rewrite(0x0200_09C0, 1, 0x3640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_word_rewrite(0x0200_0A00, 1, 0xB640);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_rewritten_source_offset(0);
}

#[test]
fn special_audio_channels_restart_from_the_programmed_source_after_split_halfword_disable_and_re_enable() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_0B00, 0x0200_0B40);

    scenario.prime_initial_refill();
    scenario.stage_count_and_control_halfword_rewrite(0x0200_0B80, 0x0200_0BC0, 1, 0x3640);
    scenario.assert_register_state(1, 0x3640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_halfword_rewrite(0x0200_0C00, 0x0200_0C40, 1, 0xB640);
    scenario.assert_register_state(1, 0xB640);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_original_source_offset(0);
}

#[test]
fn special_audio_channels_restart_from_the_rewritten_source_after_a_dma_owned_halfword_source_rewrite_and_re_enable() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_0CC0, 0x0200_0D00);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_lower_halfword(0x0200_0D40);
    scenario.assert_source_lower_halfword(0x0D00);
    scenario.assert_binding_state(true);
    scenario.stage_count_and_control_halfword_rewrite(0x0200_0D80, 0x0200_0DC0, 1, 0x3640);
    scenario.assert_register_state(1, 0x3640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_halfword_rewrite(0x0200_0E00, 0x0200_0E40, 1, 0xB640);
    scenario.assert_register_state(1, 0xB640);
    scenario.assert_binding_state(true);
    scenario.assert_manual_special_refill_from_rewritten_source_offset(0);
}

#[test]
fn mixed_dual_channel_refills_resume_with_independent_source_latch_state_when_dma_owned_source_rewrites_and_special_timing_restores_happen_before_one_machine_step()
 {
    let mut scenario = MixedDualChannelSpecialAudioSourceRewriteScenario::new();

    scenario.prime_initial_refill();
    scenario.rewrite_sources_and_disable_special_mode();
    scenario.restore_channel_a_special_binding_and_disable_channel_b();
    scenario.restore_channel_b_special_binding();
    scenario.assert_resumed_refill_behavior();
}

#[test]
fn mixed_dual_channel_refills_resume_with_independent_source_latch_state_when_dma_owned_halfword_source_and_control_rewrites_and_special_timing_restores_happen_before_one_machine_step()
 {
    let mut scenario = MixedDualChannelSpecialAudioSourceRewriteScenario::new();

    scenario.prime_initial_refill();
    scenario.rewrite_sources_and_disable_special_mode_with_halfword_writes();
    scenario.restore_channel_a_special_binding_and_disable_channel_b_with_halfword_writes();
    scenario.restore_channel_b_special_binding_with_halfword_writes();
    scenario.assert_resumed_refill_behavior();
}

#[test]
fn timer_driven_refills_resume_with_the_existing_source_latch_when_dma_owned_word_source_and_control_rewrites_restore_special_timing_while_enabled() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_1900, 0x0200_1940);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_word(0x0200_1980);
    scenario.assert_binding_state(true);
    scenario.stage_count_and_control_word_rewrite(0x0200_19C0, 2, 0xB640);
    scenario.assert_register_state(2, 0xB640);
    scenario.assert_binding_state(true);
    scenario.stage_count_and_control_word_rewrite(0x0200_1A00, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_word_rewrite(0x0200_1A40, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_timer_refills_resume(0x11);
}

#[test]
fn timer_driven_refills_resume_from_the_rewritten_source_when_dma_owned_word_source_and_control_rewrites_restore_special_timing_after_re_enable() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_1F00, 0x0200_1F40);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_word(0x0200_1F80);
    scenario.assert_binding_state(true);
    scenario.stage_count_and_control_word_rewrite(0x0200_1FC0, 2, 0xB640);
    scenario.assert_register_state(2, 0xB640);
    scenario.assert_binding_state(true);
    scenario.stage_count_and_control_word_rewrite(0x0200_2000, 2, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_word_rewrite(0x0200_2040, 2, 0x2640);
    scenario.assert_register_state(2, 0x2640);
    scenario.assert_binding_state(false);
    scenario.stage_count_and_control_word_rewrite(0x0200_2080, 2, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_timer_refills_resume(0xA1u8 as i8);
}

#[test]
fn timer_driven_refills_resume_with_the_existing_source_latch_when_dma_owned_halfword_source_and_control_rewrites_restore_special_timing_while_enabled() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_1B00, 0x0200_1B40);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_lower_halfword(0x0200_1B80);
    scenario.assert_source_lower_halfword(0x1B40);
    scenario.assert_binding_state(true);
    scenario.stage_count_halfword_rewrite(0x0200_1BC0, 2);
    scenario.assert_register_state(2, 0xB640);
    scenario.assert_binding_state(true);
    scenario.stage_control_halfword_rewrite(0x0200_1C00, 0xA640);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_count_halfword_rewrite(0x0200_1C40, 2);
    scenario.assert_register_state(2, 0xA640);
    scenario.assert_binding_state(false);
    scenario.stage_control_halfword_rewrite(0x0200_1C80, 0xB200);
    scenario.assert_register_state(2, 0xB200);
    scenario.assert_binding_state(true);
    scenario.assert_timer_refills_resume(0x11);
}

#[test]
fn timer_driven_refills_resume_from_the_rewritten_source_when_dma_owned_halfword_source_and_control_rewrites_restore_special_timing_after_re_enable() {
    let mut scenario = SpecialAudioSourceRewriteScenario::new(0x0200_1D00, 0x0200_1D40);

    scenario.prime_initial_refill();
    scenario.stage_source_rewrite_lower_halfword(0x0200_1D80);
    scenario.assert_source_lower_halfword(0x1D40);
    scenario.assert_binding_state(true);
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
    scenario.assert_timer_refills_resume(0xA1u8 as i8);
}
