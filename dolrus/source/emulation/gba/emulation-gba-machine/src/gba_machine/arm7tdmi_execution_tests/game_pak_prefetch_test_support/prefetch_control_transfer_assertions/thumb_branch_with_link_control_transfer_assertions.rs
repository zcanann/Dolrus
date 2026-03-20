use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::super::execution_test_support::{
    build_thumb_game_pak_control_transfer_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine,
};
use super::super::prefetch_assertion_support::assert_game_pak_prefetch_state;
use super::super::prefetch_scenarios::{
    THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ThumbBranchWithLinkControlTransferPrefetchExpectation, thumb_branch_with_link_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation, thumb_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation,
};

use super::shared_control_transfer_assertion_support::{
    GAME_PAK_BASELINE_WAITCNT, GAME_PAK_PREFETCHED_WAITCNT, ROM0_TO_ROM1_BASELINE_WAITCNT, ROM0_TO_ROM1_PREFETCHED_WAITCNT, ROM1_TO_ROM2_BASELINE_WAITCNT,
    ROM1_TO_ROM2_PREFETCHED_WAITCNT, THUMB_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS, THUMB_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS,
    THUMB_PREFETCH_SOURCE_OPCODE_BITS, THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS,
    THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS, THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS,
    THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS, assert_link_register_control_transfer_step, assert_prefetch_source_step,
    assert_program_counter, assert_target_step, expected_game_pak_prefetch_source_cycle_count, expected_game_pak_prefetch_source_state,
    expected_thumb_branch_with_link_post_prefix_prefetch_state,
};

pub(in super::super::super) fn assert_game_pak_thumb_branch_with_link_control_transfer_prefetch_scenario() {
    assert_thumb_branch_with_link_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_BASELINE_WAITCNT, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_PREFETCHED_WAITCNT, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        thumb_branch_with_link_control_transfer_prefetch_expectation(3, 1, 10, 8),
    );
}

pub(in super::super::super) fn assert_game_pak_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_scenario() {
    assert_rom_boundary_thumb_branch_with_link_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
            ROM0_TO_ROM1_BASELINE_WAITCNT,
            THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        ),
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
            ROM0_TO_ROM1_PREFETCHED_WAITCNT,
            THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        ),
        THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS,
        thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(4, 4, 12, 12),
    );
}

pub(in super::super::super) fn assert_game_pak_rom1_to_rom2_thumb_branch_with_link_control_transfer_prefetch_scenario() {
    assert_rom_boundary_thumb_branch_with_link_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(
            ROM1_TO_ROM2_BASELINE_WAITCNT,
            THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        ),
        build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(
            ROM1_TO_ROM2_PREFETCHED_WAITCNT,
            THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        ),
        THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS,
        THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS,
        thumb_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation(5, 5, 12, 12),
    );
}

fn assert_thumb_branch_with_link_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    assert_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut baseline_machine,
        expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Thumb, false),
        expectation.baseline_branch_prefix_cycles,
        expectation.baseline_branch_suffix_cycles,
        None,
        None,
        expectation,
    );
    assert_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Thumb, true),
        expectation.prefetched_branch_prefix_cycles,
        expectation.prefetched_branch_suffix_cycles,
        expected_game_pak_prefetch_source_state(ArmExecutionMode::Thumb),
        expected_thumb_branch_with_link_post_prefix_prefetch_state(),
        expectation,
    );
}

fn assert_rom_boundary_thumb_branch_with_link_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    branch_prefix_instruction_address: u32,
    branch_suffix_instruction_address: u32,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    assert_rom_boundary_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut baseline_machine,
        branch_prefix_instruction_address,
        branch_suffix_instruction_address,
        expectation.baseline_branch_prefix_cycles,
        expectation.baseline_branch_suffix_cycles,
        None,
        expectation,
    );
    assert_rom_boundary_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut prefetched_machine,
        branch_prefix_instruction_address,
        branch_suffix_instruction_address,
        expectation.prefetched_branch_prefix_cycles,
        expectation.prefetched_branch_suffix_cycles,
        None,
        expectation,
    );
}

fn assert_thumb_branch_with_link_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    branch_prefix_cycle_count: u32,
    branch_suffix_cycle_count: u32,
    post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_prefix_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter =
        super::super::prefetch_assertion_support::expected_post_refill_program_counter(ArmExecutionMode::Thumb, expectation.target_instruction_address);
    assert_prefetch_source_step(machine, ArmExecutionMode::Thumb, THUMB_PREFETCH_SOURCE_OPCODE_BITS, source_cycle_count);
    assert_game_pak_prefetch_state(machine, post_source_prefetch_state);
    assert_link_register_control_transfer_step(
        machine,
        THUMB_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS,
        expectation.branch_prefix_opcode_bits,
        branch_prefix_cycle_count,
        expectation.branch_prefix_link_register_value,
    );
    assert_game_pak_prefetch_state(machine, post_prefix_prefetch_state);
    assert_link_register_control_transfer_step(
        machine,
        THUMB_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS,
        expectation.branch_suffix_opcode_bits,
        branch_suffix_cycle_count,
        expectation.branch_suffix_link_register_value,
    );
    assert_completed_thumb_branch_with_link_control_transfer_machine_behavior(machine, expected_post_control_transfer_program_counter, expectation);
}

fn assert_rom_boundary_thumb_branch_with_link_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    branch_prefix_instruction_address: u32,
    branch_suffix_instruction_address: u32,
    branch_prefix_cycle_count: u32,
    branch_suffix_cycle_count: u32,
    post_prefix_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter =
        super::super::prefetch_assertion_support::expected_post_refill_program_counter(ArmExecutionMode::Thumb, expectation.target_instruction_address);
    assert_link_register_control_transfer_step(
        machine,
        branch_prefix_instruction_address,
        expectation.branch_prefix_opcode_bits,
        branch_prefix_cycle_count,
        expectation.branch_prefix_link_register_value,
    );
    assert_game_pak_prefetch_state(machine, post_prefix_prefetch_state);
    assert_link_register_control_transfer_step(
        machine,
        branch_suffix_instruction_address,
        expectation.branch_suffix_opcode_bits,
        branch_suffix_cycle_count,
        expectation.branch_suffix_link_register_value,
    );
    assert_completed_thumb_branch_with_link_control_transfer_machine_behavior(machine, expected_post_control_transfer_program_counter, expectation);
}

fn assert_completed_thumb_branch_with_link_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    expected_post_control_transfer_program_counter: u32,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    assert_game_pak_prefetch_state(machine, None);
    assert_target_step(
        machine,
        ArmExecutionMode::Thumb,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}
