use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_program_status_register, assert_register_expectations,
    expected_post_refill_program_counter, read_program_status_register,
};
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_arm_condition_failed_assertion_support::{
    ARM_CONDITION_FAILED_PROFILE, ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE, ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE, ArmConditionFailedProfile,
    ArmConditionFailedSourcePreparation, CONDITION_FAILED_BASELINE_WAITCNT, CONDITION_FAILED_PREFETCHED_WAITCNT, assert_condition_failed_zero_flag_still_set,
    assert_prefetched_arm_condition_failed_step, prepare_prefetched_arm_condition_failed_source_state,
};

const CONDITION_FAILED_LOAD_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x1592_F000;
const CONDITION_FAILED_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS: u32 = 0x15B2_F004;
const CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x11D2_F0B0;
const CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS: u32 = 0x11F2_F0B4;
const CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x11D2_F0D0;
const CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS: u32 = 0x11F2_F0D4;
const CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x11D2_F0F0;
const CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS: u32 = 0x11F2_F0F4;
const BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0xE12F_FF13;
const TARGET_OPCODE_BITS: u32 = 0x0000_2505;

const SAME_BANK_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 4] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x0300_0100,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0800_0021,
    },
];
const ROM0_TO_ROM1_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 4] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x0300_0100,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0A00_0021,
    },
];
const ROM1_TO_ROM2_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 4] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x0300_0100,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0C00_0021,
    },
];

struct ArmConditionFailedProgramCounterLoadBranchExchangeScenario {
    profile: ArmConditionFailedProfile,
    source_preparation: ArmConditionFailedSourcePreparation,
    condition_failed_opcode_bits: u32,
    baseline_cycle_counts: [u32; 4],
    prefetched_cycle_counts: [u32; 4],
    branch_exchange_instruction_address: u32,
    target_instruction_address: u32,
    preserved_register_expectations: &'static [RegisterExpectation],
}

pub(in super::super::super) fn assert_arm_condition_failed_load_program_counter_branch_exchange_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(build_machine, CONDITION_FAILED_LOAD_PROGRAM_COUNTER_OPCODE_BITS);
}

pub(in super::super::super) fn assert_arm_condition_failed_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_halfword_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_halfword_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_signed_byte_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_signed_byte_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_signed_halfword_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_signed_halfword_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_halfword_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_halfword_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_halfword_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_halfword_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_BYTE_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_OPCODE_BITS,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_writeback_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
        build_machine,
        CONDITION_FAILED_SIGNED_HALFWORD_LOAD_PROGRAM_COUNTER_WRITEBACK_OPCODE_BITS,
    );
}

fn assert_same_bank_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_program_counter_load_branch_exchange_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedProgramCounterLoadBranchExchangeScenario {
            profile: ARM_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::ExecuteSourceStep,
            condition_failed_opcode_bits,
            baseline_cycle_counts: [14, 6, 13, 3],
            prefetched_cycle_counts: [13, 1, 10, 3],
            branch_exchange_instruction_address: 0x0800_0008,
            target_instruction_address: 0x0800_0020,
            preserved_register_expectations: &SAME_BANK_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

fn assert_rom0_to_rom1_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_program_counter_load_branch_exchange_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedProgramCounterLoadBranchExchangeScenario {
            profile: ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits,
            baseline_cycle_counts: [14, 6, 16, 5],
            prefetched_cycle_counts: [13, 1, 13, 5],
            branch_exchange_instruction_address: 0x09FF_FFFC,
            target_instruction_address: 0x0A00_0020,
            preserved_register_expectations: &ROM0_TO_ROM1_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

fn assert_rom1_to_rom2_condition_failed_program_counter_load_branch_exchange_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_program_counter_load_branch_exchange_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedProgramCounterLoadBranchExchangeScenario {
            profile: ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits,
            baseline_cycle_counts: [17, 10, 17, 2],
            prefetched_cycle_counts: [19, 1, 17, 2],
            branch_exchange_instruction_address: 0x0BFF_FFFC,
            target_instruction_address: 0x0C00_0020,
            preserved_register_expectations: &ROM1_TO_ROM2_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

fn assert_arm_condition_failed_program_counter_load_branch_exchange_prefetch_behavior_for_scenario(
    build_machine: fn(u16) -> GbaMachine,
    scenario: ArmConditionFailedProgramCounterLoadBranchExchangeScenario,
) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        scenario.baseline_cycle_counts,
        scenario.prefetched_cycle_counts,
    );

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let mut expected_post_branch_exchange_program_status_register = expected_program_status_register;
    expected_post_branch_exchange_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);

    prepare_prefetched_arm_condition_failed_source_state(&mut prefetched_machine, scenario.profile, scenario.source_preparation);
    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, scenario.condition_failed_opcode_bits, scenario.profile);
    assert_condition_failed_zero_flag_still_set(&prefetched_machine);
    assert_register_expectations(&prefetched_machine, scenario.preserved_register_expectations);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        scenario.branch_exchange_instruction_address,
        BRANCH_EXCHANGE_OPCODE_BITS,
        scenario.prefetched_cycle_counts[2],
    );
    assert_register_expectations(&prefetched_machine, scenario.preserved_register_expectations);
    assert_program_status_register(&prefetched_machine, expected_post_branch_exchange_program_status_register);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        expected_post_refill_program_counter(ArmExecutionMode::Thumb, scenario.target_instruction_address)
    );
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        scenario.target_instruction_address,
        TARGET_OPCODE_BITS,
        scenario.prefetched_cycle_counts[3],
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );
}
