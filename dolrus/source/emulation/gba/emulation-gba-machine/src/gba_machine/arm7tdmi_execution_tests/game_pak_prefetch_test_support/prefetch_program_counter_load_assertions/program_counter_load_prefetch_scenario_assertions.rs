use super::super::prefetch_scenarios::{ArmProgramCounterLoadPrefetchRegion, ArmProgramCounterLoadPrefetchScenario};
use super::non_rom_program_counter_load_assertions::assert_non_rom_program_counter_load_prefetch_scenario;
use super::rom0_to_rom1_program_counter_load_assertions::assert_rom0_to_rom1_program_counter_load_prefetch_scenario;
use super::rom1_to_rom2_program_counter_load_assertions::assert_rom1_to_rom2_program_counter_load_prefetch_scenario;
use super::shared_program_counter_load_assertion_support::{arm_program_counter_load_writeback_enabled, program_counter_load_base_writeback_expectation};

pub(in super::super::super) fn assert_arm_program_counter_load_prefetch_scenario(scenario: ArmProgramCounterLoadPrefetchScenario) {
    let writeback_enabled = arm_program_counter_load_writeback_enabled(scenario.writeback);
    let base_writeback_expectation = program_counter_load_base_writeback_expectation(scenario.writeback);

    match scenario.region {
        ArmProgramCounterLoadPrefetchRegion::NonRom => {
            assert_non_rom_program_counter_load_prefetch_scenario(scenario, writeback_enabled, base_writeback_expectation);
        }
        ArmProgramCounterLoadPrefetchRegion::Rom0ToRom1 => {
            assert_rom0_to_rom1_program_counter_load_prefetch_scenario(scenario, writeback_enabled, base_writeback_expectation);
        }
        ArmProgramCounterLoadPrefetchRegion::Rom1ToRom2 => {
            assert_rom1_to_rom2_program_counter_load_prefetch_scenario(scenario, writeback_enabled, base_writeback_expectation);
        }
    }
}
