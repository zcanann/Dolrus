use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, ThumbGamePakPrefetchControlTransferScenario, build_arm_game_pak_control_transfer_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_control_transfer_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine,
};
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_register_expectation, expected_post_refill_program_counter,
};
use super::super::prefetch_scenarios::{
    ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO, ARM_BRANCH_PREFETCH_SCENARIO, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
    ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO, ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
    ARM_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO, ARM_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_ROM1_TO_ROM2_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, GamePakRom0ToRom1SingleControlTransferPrefetchScenario,
    GamePakRom1ToRom2SingleControlTransferPrefetchScenario, GamePakSingleControlTransferPrefetchScenario, RegisterExpectation,
    RomBoundarySingleControlTransferPrefetchExpectation, SingleControlTransferPrefetchExpectation, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
    THUMB_BRANCH_PREFETCH_SCENARIO, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
    THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
    THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO, THUMB_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO,
    THUMB_ROM1_TO_ROM2_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, arm_branch_control_transfer_prefetch_expectation,
    arm_branch_exchange_program_counter_control_transfer_prefetch_expectation, arm_branch_with_link_control_transfer_prefetch_expectation,
    arm_register_move_program_counter_control_transfer_prefetch_expectation, arm_rom0_to_rom1_branch_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_register_move_program_counter_control_transfer_prefetch_expectation, arm_rom1_to_rom2_branch_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_register_move_program_counter_control_transfer_prefetch_expectation, thumb_branch_control_transfer_prefetch_expectation,
    thumb_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_high_register_move_program_counter_control_transfer_prefetch_expectation, thumb_rom0_to_rom1_branch_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_high_register_move_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_branch_control_transfer_prefetch_expectation, thumb_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_high_register_move_program_counter_control_transfer_prefetch_expectation,
};

use super::shared_control_transfer_assertion_support::{
    GAME_PAK_BASELINE_WAITCNT, GAME_PAK_PREFETCHED_WAITCNT, PREFETCH_SOURCE_REGISTER_EXPECTATION, ROM0_TO_ROM1_BASELINE_WAITCNT,
    ROM0_TO_ROM1_PREFETCHED_WAITCNT, ROM1_TO_ROM2_BASELINE_WAITCNT, ROM1_TO_ROM2_PREFETCHED_WAITCNT, assert_execution_mode, assert_program_counter,
    assert_seeded_instruction_program_counter, assert_source_step, assert_target_step, expected_game_pak_prefetch_source_cycle_count,
    expected_game_pak_prefetch_source_state, expected_rom_boundary_prefetch_source_state, seed_rom_boundary_control_transfer_prefetch_machine,
};

#[derive(Clone, Copy)]
enum RomBoundarySingleControlTransferSourcePreparation {
    None,
    SeedPrefetchedState(Option<GbaMachineArm7tdmiGamePakPrefetchState>),
}

pub(in super::super::super) fn assert_game_pak_single_control_transfer_prefetch_scenario(scenario: GamePakSingleControlTransferPrefetchScenario) {
    match scenario {
        GamePakSingleControlTransferPrefetchScenario::ArmBranch => {
            assert_arm_single_control_transfer_prefetch_scenario(ARM_BRANCH_PREFETCH_SCENARIO, arm_branch_control_transfer_prefetch_expectation())
        }
        GamePakSingleControlTransferPrefetchScenario::ArmBranchWithLink => assert_arm_single_control_transfer_prefetch_scenario(
            ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
            arm_branch_with_link_control_transfer_prefetch_expectation(),
        ),
        GamePakSingleControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter => assert_arm_single_control_transfer_prefetch_scenario(
            ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
            arm_register_move_program_counter_control_transfer_prefetch_expectation(),
        ),
        GamePakSingleControlTransferPrefetchScenario::ArmBranchExchangeToThumb => assert_arm_single_control_transfer_prefetch_scenario(
            ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
            arm_branch_exchange_program_counter_control_transfer_prefetch_expectation(),
        ),
        GamePakSingleControlTransferPrefetchScenario::ThumbBranch => {
            assert_thumb_single_control_transfer_prefetch_scenario(THUMB_BRANCH_PREFETCH_SCENARIO, thumb_branch_control_transfer_prefetch_expectation())
        }
        GamePakSingleControlTransferPrefetchScenario::ThumbHighRegisterMoveProgramCounter => assert_thumb_single_control_transfer_prefetch_scenario(
            THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
            thumb_high_register_move_program_counter_control_transfer_prefetch_expectation(),
        ),
        GamePakSingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm => assert_thumb_single_control_transfer_prefetch_scenario(
            THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
            thumb_branch_exchange_program_counter_control_transfer_prefetch_expectation(),
        ),
    }
}

pub(in super::super::super) fn assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(
    scenario: GamePakRom0ToRom1SingleControlTransferPrefetchScenario
) {
    match scenario {
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmBranch => assert_arm_rom0_to_rom1_single_control_transfer_prefetch_scenario(
            ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
            arm_rom0_to_rom1_branch_control_transfer_prefetch_expectation(26, 21),
        ),
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmBranchWithLink => assert_arm_rom0_to_rom1_single_control_transfer_prefetch_scenario(
            ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
            arm_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(26, 21),
        ),
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter => {
            assert_arm_rom0_to_rom1_single_control_transfer_prefetch_scenario(
                ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
                arm_rom0_to_rom1_register_move_program_counter_control_transfer_prefetch_expectation(26, 21),
            )
        }
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmBranchExchangeToThumb => assert_arm_rom0_to_rom1_single_control_transfer_prefetch_scenario(
            ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
            arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(16, 11),
        ),
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ThumbBranch => assert_thumb_rom0_to_rom1_single_control_transfer_prefetch_scenario(
            THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
            thumb_rom0_to_rom1_branch_control_transfer_prefetch_expectation(14, 11),
        ),
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ThumbHighRegisterMoveProgramCounter => {
            assert_thumb_rom0_to_rom1_single_control_transfer_prefetch_scenario(
                THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
                thumb_rom0_to_rom1_high_register_move_program_counter_control_transfer_prefetch_expectation(14, 11),
            )
        }
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm => {
            assert_thumb_rom0_to_rom1_single_control_transfer_prefetch_scenario(
                THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
                thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(24, 21),
            )
        }
    }
}

pub(in super::super::super) fn assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(
    scenario: GamePakRom1ToRom2SingleControlTransferPrefetchScenario
) {
    match scenario {
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmBranch => assert_arm_rom1_to_rom2_single_control_transfer_prefetch_scenario(
            ARM_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO,
            arm_rom1_to_rom2_branch_control_transfer_prefetch_expectation(21, 12),
        ),
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmBranchWithLink => assert_arm_rom1_to_rom2_single_control_transfer_prefetch_scenario(
            ARM_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
            arm_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation(21, 12),
        ),
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter => {
            assert_arm_rom1_to_rom2_single_control_transfer_prefetch_scenario(
                ARM_ROM1_TO_ROM2_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
                arm_rom1_to_rom2_register_move_program_counter_control_transfer_prefetch_expectation(21, 12),
            )
        }
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmBranchExchangeToThumb => assert_arm_rom1_to_rom2_single_control_transfer_prefetch_scenario(
            ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
            arm_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation(17, 8),
        ),
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ThumbBranch => assert_thumb_rom1_to_rom2_single_control_transfer_prefetch_scenario(
            THUMB_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO,
            thumb_rom1_to_rom2_branch_control_transfer_prefetch_expectation(12, 8),
        ),
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ThumbHighRegisterMoveProgramCounter => {
            assert_thumb_rom1_to_rom2_single_control_transfer_prefetch_scenario(
                THUMB_ROM1_TO_ROM2_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
                thumb_rom1_to_rom2_high_register_move_program_counter_control_transfer_prefetch_expectation(12, 8),
            )
        }
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm => {
            assert_thumb_rom1_to_rom2_single_control_transfer_prefetch_scenario(
                THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
                thumb_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation(16, 12),
            )
        }
    }
}

fn assert_single_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    assert_single_control_transfer_machine_behavior(
        &mut baseline_machine,
        expected_game_pak_prefetch_source_cycle_count(expectation.source_execution_mode, false),
        expectation.baseline_control_transfer_cycles,
        None,
        expectation,
    );
    assert_single_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expected_game_pak_prefetch_source_cycle_count(expectation.source_execution_mode, true),
        expectation.prefetched_control_transfer_cycles,
        expected_game_pak_prefetch_source_state(expectation.source_execution_mode),
        expectation,
    );
}

fn assert_rom_boundary_single_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    assert_rom_boundary_single_control_transfer_machine_behavior(
        &mut baseline_machine,
        expectation.baseline_control_transfer_cycles,
        expectation,
        RomBoundarySingleControlTransferSourcePreparation::None,
    );
    let prefetched_prefetch_state =
        expected_rom_boundary_prefetch_source_state(expectation.control_transfer_execution_mode, expectation.control_transfer_instruction_address);
    assert_rom_boundary_single_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expectation.prefetched_control_transfer_cycles,
        expectation,
        RomBoundarySingleControlTransferSourcePreparation::SeedPrefetchedState(prefetched_prefetch_state),
    );
}

fn assert_arm_single_control_transfer_prefetch_scenario(
    scenario: ArmGamePakPrefetchControlTransferScenario<'static>,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_BASELINE_WAITCNT, scenario),
        build_arm_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_PREFETCHED_WAITCNT, scenario),
        expectation,
    );
}

fn assert_thumb_single_control_transfer_prefetch_scenario(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'static>,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    assert_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_BASELINE_WAITCNT, scenario),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_PREFETCHED_WAITCNT, scenario),
        expectation,
    );
}

fn assert_arm_rom0_to_rom1_single_control_transfer_prefetch_scenario(
    scenario: ArmGamePakPrefetchControlTransferScenario<'static>,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    assert_rom_boundary_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(ROM0_TO_ROM1_BASELINE_WAITCNT, scenario),
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(ROM0_TO_ROM1_PREFETCHED_WAITCNT, scenario),
        expectation,
    );
}

fn assert_thumb_rom0_to_rom1_single_control_transfer_prefetch_scenario(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'static>,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    assert_rom_boundary_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(ROM0_TO_ROM1_BASELINE_WAITCNT, scenario),
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(ROM0_TO_ROM1_PREFETCHED_WAITCNT, scenario),
        expectation,
    );
}

fn assert_arm_rom1_to_rom2_single_control_transfer_prefetch_scenario(
    scenario: ArmGamePakPrefetchControlTransferScenario<'static>,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    assert_rom_boundary_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(ROM1_TO_ROM2_BASELINE_WAITCNT, scenario),
        build_arm_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(ROM1_TO_ROM2_PREFETCHED_WAITCNT, scenario),
        expectation,
    );
}

fn assert_thumb_rom1_to_rom2_single_control_transfer_prefetch_scenario(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'static>,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    assert_rom_boundary_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(ROM1_TO_ROM2_BASELINE_WAITCNT, scenario),
        build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(ROM1_TO_ROM2_PREFETCHED_WAITCNT, scenario),
        expectation,
    );
}

fn assert_rom_boundary_single_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    control_transfer_cycle_count: u32,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
    source_preparation: RomBoundarySingleControlTransferSourcePreparation,
) {
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expectation.target_execution_mode, expectation.target_instruction_address);
    prepare_rom_boundary_single_control_transfer_source_state(machine, expectation, source_preparation);
    assert_next_instruction_step(
        machine,
        expectation.control_transfer_execution_mode,
        expectation.control_transfer_instruction_address,
        expectation.control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_completed_single_control_transfer_machine_behavior(
        machine,
        expected_post_control_transfer_program_counter,
        expectation.post_control_transfer_execution_mode,
        expectation.post_control_transfer_register_expectation,
        expectation.target_execution_mode,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn prepare_rom_boundary_single_control_transfer_source_state(
    machine: &mut GbaMachine,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
    source_preparation: RomBoundarySingleControlTransferSourcePreparation,
) {
    match source_preparation {
        RomBoundarySingleControlTransferSourcePreparation::None => assert_game_pak_prefetch_state(machine, None),
        RomBoundarySingleControlTransferSourcePreparation::SeedPrefetchedState(pre_control_transfer_prefetch_state) => {
            seed_rom_boundary_control_transfer_prefetch_machine(machine, pre_control_transfer_prefetch_state);
            seed_single_control_transfer_source_register_state(machine);
            assert_seeded_prefetched_single_control_transfer_source_state(machine, pre_control_transfer_prefetch_state, expectation);
        }
    }
}

fn assert_seeded_prefetched_single_control_transfer_source_state(
    machine: &GbaMachine,
    pre_control_transfer_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    assert_seeded_instruction_program_counter(
        machine,
        expectation.control_transfer_execution_mode,
        expectation.control_transfer_instruction_address,
    );
    assert_game_pak_prefetch_state(machine, pre_control_transfer_prefetch_state);
    assert_register_expectation(machine, PREFETCH_SOURCE_REGISTER_EXPECTATION);
}

fn seed_single_control_transfer_source_register_state(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(PREFETCH_SOURCE_REGISTER_EXPECTATION.register_index, PREFETCH_SOURCE_REGISTER_EXPECTATION.value)
        })
        .unwrap();
}

fn assert_single_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    control_transfer_cycle_count: u32,
    post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expectation.target_execution_mode, expectation.target_instruction_address);
    assert_source_step(
        machine,
        expectation.source_execution_mode,
        expectation.source_opcode_bits,
        source_cycle_count,
        expectation.source_register_expectation,
    );
    assert_game_pak_prefetch_state(machine, post_source_prefetch_state);
    assert_next_instruction_step(
        machine,
        expectation.control_transfer_execution_mode,
        expectation.control_transfer_instruction_address,
        expectation.control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_completed_single_control_transfer_machine_behavior(
        machine,
        expected_post_control_transfer_program_counter,
        expectation.post_control_transfer_execution_mode,
        expectation.post_control_transfer_register_expectation,
        expectation.target_execution_mode,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn assert_completed_single_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    expected_post_control_transfer_program_counter: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
) {
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    assert_game_pak_prefetch_state(machine, None);
    if let Some(execution_mode) = post_control_transfer_execution_mode {
        assert_execution_mode(machine, execution_mode);
    }
    if let Some(register_expectation) = post_control_transfer_register_expectation {
        assert_register_expectation(machine, register_expectation);
    }
    assert_target_step(
        machine,
        target_execution_mode,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    );
}
