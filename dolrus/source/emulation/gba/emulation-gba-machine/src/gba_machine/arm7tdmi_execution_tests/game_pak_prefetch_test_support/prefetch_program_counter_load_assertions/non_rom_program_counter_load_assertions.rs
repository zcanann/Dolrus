use super::super::super::execution_test_support::{
    build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine, build_arm_game_pak_program_counter_load_prefetch_test_machine,
};
use super::super::prefetch_scenarios::{ArmProgramCounterLoadPrefetchScenario, ArmProgramCounterLoadPrefetchTarget, RegisterExpectation};
use super::shared_program_counter_load_assertion_support::{
    ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS, ArmProgramCounterLoadSourcePreparation, MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
    NON_ROM_BASELINE_WAITCNT, NON_ROM_PREFETCHED_WAITCNT, SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback,
};

pub(super) fn assert_non_rom_program_counter_load_prefetch_scenario(
    scenario: ArmProgramCounterLoadPrefetchScenario,
    writeback_enabled: bool,
    base_writeback_expectation: Option<RegisterExpectation>,
) {
    match scenario.target {
        ArmProgramCounterLoadPrefetchTarget::GamePak => {
            assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
                |waitcnt| {
                    build_arm_game_pak_program_counter_load_prefetch_test_machine(
                        scenario.opcode_bits,
                        super::shared_program_counter_load_assertion_support::GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
                        writeback_enabled,
                        waitcnt,
                    )
                },
                NON_ROM_BASELINE_WAITCNT,
                NON_ROM_PREFETCHED_WAITCNT,
                ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
                scenario.opcode_bits,
                SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
                base_writeback_expectation,
                ArmProgramCounterLoadSourcePreparation::None,
            );
        }
        ArmProgramCounterLoadPrefetchTarget::Bios => {
            assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
                |waitcnt| {
                    build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(
                        scenario.opcode_bits,
                        super::shared_program_counter_load_assertion_support::BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
                        writeback_enabled,
                        waitcnt,
                    )
                },
                NON_ROM_BASELINE_WAITCNT,
                NON_ROM_PREFETCHED_WAITCNT,
                ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
                scenario.opcode_bits,
                MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
                base_writeback_expectation,
                ArmProgramCounterLoadSourcePreparation::None,
            );
        }
    }
}
