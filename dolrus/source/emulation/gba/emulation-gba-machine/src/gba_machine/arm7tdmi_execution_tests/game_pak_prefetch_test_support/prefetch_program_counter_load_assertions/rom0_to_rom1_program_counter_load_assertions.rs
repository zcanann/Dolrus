use super::super::super::execution_test_support::{
    build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine,
};
use super::super::prefetch_scenarios::{ArmProgramCounterLoadPrefetchScenario, ArmProgramCounterLoadPrefetchTarget, RegisterExpectation};
use super::shared_program_counter_load_assertion_support::{
    ArmProgramCounterLoadSourcePreparation, GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS, ROM0_TO_ROM1_BASELINE_WAITCNT,
    ROM0_TO_ROM1_MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION, ROM0_TO_ROM1_PREFETCHED_WAITCNT,
    ROM0_TO_ROM1_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION, assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback,
    expected_rom0_to_rom1_prefetch_source_state,
};

pub(super) fn assert_rom0_to_rom1_program_counter_load_prefetch_scenario(
    scenario: ArmProgramCounterLoadPrefetchScenario,
    writeback_enabled: bool,
    base_writeback_expectation: Option<RegisterExpectation>,
) {
    match scenario.target {
        ArmProgramCounterLoadPrefetchTarget::GamePak => {
            assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
                |waitcnt| build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(scenario.opcode_bits, writeback_enabled, waitcnt),
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
                scenario.opcode_bits,
                ROM0_TO_ROM1_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
                base_writeback_expectation,
                ArmProgramCounterLoadSourcePreparation::SeedPrefetchedState(expected_rom0_to_rom1_prefetch_source_state()),
            );
        }
        ArmProgramCounterLoadPrefetchTarget::Bios => {
            assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
                |waitcnt| {
                    build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(scenario.opcode_bits, writeback_enabled, waitcnt)
                },
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
                scenario.opcode_bits,
                ROM0_TO_ROM1_MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
                base_writeback_expectation,
                ArmProgramCounterLoadSourcePreparation::SeedPrefetchedState(expected_rom0_to_rom1_prefetch_source_state()),
            );
        }
    }
}
