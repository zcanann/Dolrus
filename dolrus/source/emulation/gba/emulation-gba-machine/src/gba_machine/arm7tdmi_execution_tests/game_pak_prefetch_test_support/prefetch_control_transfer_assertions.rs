use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::control_transfer_test_assertions::assert_block_transfer_program_counter_control_transfer_refill;
use super::super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, ThumbGamePakPrefetchControlTransferScenario, build_arm_game_pak_control_transfer_prefetch_test_machine,
    build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine, build_thumb_game_pak_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_pop_program_counter_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_pop_program_counter_prefetch_test_machine,
};
use super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_missing_saved_program_status_register, assert_next_instruction_step, assert_program_status_register,
    assert_register_expectation, assert_saved_program_status_register, expected_post_refill_program_counter, read_saved_program_status_register,
};
use super::prefetch_scenarios::{
    ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO, ARM_BRANCH_PREFETCH_SCENARIO, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
    ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO, ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
    ARM_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO, ARM_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_ROM1_TO_ROM2_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, BlockTransferProgramCounterControlTransferPrefetchExpectation,
    GamePakBlockTransferControlTransferPrefetchScenario, GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario,
    GamePakRom0ToRom1SingleControlTransferPrefetchScenario, GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario,
    GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario, GamePakRom1ToRom2SingleControlTransferPrefetchScenario,
    GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario, GamePakSingleControlTransferPrefetchScenario,
    GamePakStatusRestoringControlTransferPrefetchScenario, RegisterExpectation, RomBoundarySingleControlTransferPrefetchExpectation,
    SingleControlTransferPrefetchExpectation, StatusRestoringProgramCounterControlTransferPrefetchExpectation, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
    THUMB_BRANCH_PREFETCH_SCENARIO, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
    THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
    THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
    THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO, THUMB_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO,
    THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_ROM1_TO_ROM2_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
    ThumbBranchWithLinkControlTransferPrefetchExpectation, arm_branch_control_transfer_prefetch_expectation,
    arm_branch_exchange_program_counter_control_transfer_prefetch_expectation, arm_branch_with_link_control_transfer_prefetch_expectation,
    arm_load_multiple_program_counter_control_transfer_prefetch_expectation, arm_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_branch_control_transfer_prefetch_expectation, arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_branch_control_transfer_prefetch_expectation, arm_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation, thumb_branch_control_transfer_prefetch_expectation,
    thumb_branch_exchange_program_counter_control_transfer_prefetch_expectation, thumb_branch_with_link_control_transfer_prefetch_expectation,
    thumb_high_register_move_program_counter_control_transfer_prefetch_expectation, thumb_pop_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_branch_control_transfer_prefetch_expectation, thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_high_register_move_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation, thumb_rom1_to_rom2_branch_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_high_register_move_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_pop_program_counter_control_transfer_prefetch_expectation,
};

const GAME_PAK_BASELINE_WAITCNT: u16 = 0x0404;
const GAME_PAK_PREFETCHED_WAITCNT: u16 = 0x4404;
const ROM0_TO_ROM1_BASELINE_WAITCNT: u16 = 0x0414;
const ROM0_TO_ROM1_PREFETCHED_WAITCNT: u16 = 0x4414;
const ROM1_TO_ROM2_BASELINE_WAITCNT: u16 = 0x0414;
const ROM1_TO_ROM2_PREFETCHED_WAITCNT: u16 = 0x4414;

const PREFETCH_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const ARM_ROM1_TO_ROM2_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
const ARM_STATUS_RESTORING_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
const ARM_PREFETCH_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const THUMB_PREFETCH_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const PREFETCH_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const BLOCK_TRANSFER_SOURCE_BASE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0100,
};
const BLOCK_TRANSFER_SOURCE_STACK_POINTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 13,
    value: 0x0300_0100,
};

#[derive(Clone, Copy)]
enum RomBoundarySingleControlTransferSourcePreparation {
    None,
    SeedPrefetchedState(Option<GbaMachineArm7tdmiGamePakPrefetchState>),
}

#[derive(Clone, Copy)]
enum StatusRestoringProgramCounterControlTransferSourcePreparation {
    None,
    ExecuteSourceStep {
        source_cycle_count: u32,
        post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    },
    SeedPrefetchedState(Option<GbaMachineArm7tdmiGamePakPrefetchState>),
}

#[derive(Clone, Copy)]
enum RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation {
    None,
    SeedPrefetchedState(Option<GbaMachineArm7tdmiGamePakPrefetchState>),
}

fn expected_game_pak_prefetch_source_state(execution_mode: ArmExecutionMode) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match execution_mode {
        ArmExecutionMode::Arm => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 3)),
        ArmExecutionMode::Thumb => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3)),
    }
}

fn expected_thumb_branch_with_link_post_prefix_prefetch_state() -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2))
}

fn expected_rom0_to_rom1_prefetch_source_state(execution_mode: ArmExecutionMode) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match execution_mode {
        ArmExecutionMode::Arm => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFF8, 3)),
        ArmExecutionMode::Thumb => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3)),
    }
}

fn expected_rom1_to_rom2_prefetch_source_state(execution_mode: ArmExecutionMode) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match execution_mode {
        ArmExecutionMode::Arm => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFF8, 2)),
        ArmExecutionMode::Thumb => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)),
    }
}

pub(in super::super) fn assert_game_pak_single_control_transfer_prefetch_scenario(scenario: GamePakSingleControlTransferPrefetchScenario) {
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

pub(in super::super) fn assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(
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

pub(in super::super) fn assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(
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

pub(in super::super) fn assert_game_pak_thumb_branch_with_link_control_transfer_prefetch_scenario() {
    assert_thumb_branch_with_link_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_BASELINE_WAITCNT, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(GAME_PAK_PREFETCHED_WAITCNT, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        thumb_branch_with_link_control_transfer_prefetch_expectation(3, 1, 10, 8),
    );
}

pub(in super::super) fn assert_game_pak_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_scenario() {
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

pub(in super::super) fn assert_game_pak_rom1_to_rom2_thumb_branch_with_link_control_transfer_prefetch_scenario() {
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

pub(in super::super) fn assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
    scenario: GamePakBlockTransferControlTransferPrefetchScenario
) {
    match scenario {
        GamePakBlockTransferControlTransferPrefetchScenario::ArmLoadMultipleProgramCounter => {
            assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                arm_load_multiple_program_counter_control_transfer_prefetch_expectation(23, 22),
            )
        }
        GamePakBlockTransferControlTransferPrefetchScenario::ArmSpecialLoadMultipleProgramCounter => {
            assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation(17, 16),
            )
        }
        GamePakBlockTransferControlTransferPrefetchScenario::ThumbPopProgramCounter => {
            assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_thumb_game_pak_pop_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                thumb_pop_program_counter_control_transfer_prefetch_expectation(14, 13),
            )
        }
    }
}

pub(in super::super) fn assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
    scenario: GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario
) {
    match scenario {
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmEmptyLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                arm_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(43, 40),
            )
        }
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation(29, 30),
            )
        }
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmSpecialLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation(19, 20),
            )
        }
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ThumbPopProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation(17, 18),
            )
        }
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ThumbEmptyLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                thumb_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(31, 28),
            )
        }
    }
}

pub(in super::super) fn assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
    scenario: GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario
) {
    match scenario {
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmEmptyLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                arm_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(38, 29),
            )
        }
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom1_to_rom2_load_multiple_program_counter_prefetch_test_machine,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                arm_rom1_to_rom2_load_multiple_program_counter_control_transfer_prefetch_expectation(24, 19),
            )
        }
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmSpecialLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom1_to_rom2_special_load_multiple_program_counter_prefetch_test_machine,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                arm_rom1_to_rom2_special_load_multiple_program_counter_control_transfer_prefetch_expectation(20, 15),
            )
        }
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ThumbPopProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_thumb_game_pak_rom1_to_rom2_pop_program_counter_prefetch_test_machine,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                thumb_rom1_to_rom2_pop_program_counter_control_transfer_prefetch_expectation(15, 11),
            )
        }
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ThumbEmptyLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_thumb_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                thumb_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(29, 25),
            )
        }
    }
}

pub(in super::super) fn assert_game_pak_status_restoring_program_counter_control_transfer_prefetch_scenario(
    scenario: GamePakStatusRestoringControlTransferPrefetchScenario
) {
    match scenario {
        GamePakStatusRestoringControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter => {
            assert_status_restoring_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(13, 8),
            )
        }
        GamePakStatusRestoringControlTransferPrefetchScenario::ArmImmediateProgramCounter => {
            assert_status_restoring_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(8, 3),
            )
        }
    }
}

pub(in super::super) fn assert_game_pak_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_scenario(
    scenario: GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario
) {
    match scenario {
        GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter => {
            assert_rom_boundary_status_restoring_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine,
                ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(16, 11),
            )
        }
        GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario::ArmImmediateProgramCounter => {
            assert_rom_boundary_status_restoring_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine,
                ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(8, 3),
            )
        }
    }
}

pub(in super::super) fn assert_game_pak_rom1_to_rom2_status_restoring_program_counter_control_transfer_prefetch_scenario(
    scenario: GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario
) {
    match scenario {
        GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter => {
            assert_rom_boundary_status_restoring_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom1_to_rom2_status_restoring_register_move_program_counter_prefetch_test_machine,
                ARM_ROM1_TO_ROM2_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                arm_rom1_to_rom2_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(17, 8),
            )
        }
        GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario::ArmImmediateProgramCounter => {
            assert_rom_boundary_status_restoring_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom1_to_rom2_status_restoring_immediate_program_counter_prefetch_test_machine,
                ARM_ROM1_TO_ROM2_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                arm_rom1_to_rom2_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(12, 3),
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

fn assert_status_restoring_program_counter_control_transfer_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    let mut baseline_machine = build_machine(baseline_waitcnt);
    let mut prefetched_machine = build_machine(prefetched_waitcnt);

    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut baseline_machine,
        expectation,
        ARM_STATUS_RESTORING_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        expectation.baseline_control_transfer_cycles,
        StatusRestoringProgramCounterControlTransferSourcePreparation::ExecuteSourceStep {
            source_cycle_count: expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Arm, false),
            post_source_prefetch_state: None,
        },
    );
    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expectation,
        ARM_STATUS_RESTORING_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        expectation.prefetched_control_transfer_cycles,
        StatusRestoringProgramCounterControlTransferSourcePreparation::ExecuteSourceStep {
            source_cycle_count: expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Arm, true),
            post_source_prefetch_state: expected_game_pak_prefetch_source_state(ArmExecutionMode::Arm),
        },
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

fn assert_rom_boundary_status_restoring_program_counter_control_transfer_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    control_transfer_instruction_address: u32,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    let mut baseline_machine = build_machine(baseline_waitcnt);
    let mut prefetched_machine = build_machine(prefetched_waitcnt);

    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut baseline_machine,
        expectation,
        control_transfer_instruction_address,
        expectation.baseline_control_transfer_cycles,
        StatusRestoringProgramCounterControlTransferSourcePreparation::None,
    );
    let prefetched_prefetch_state = expected_rom_boundary_prefetch_source_state(ArmExecutionMode::Arm, control_transfer_instruction_address);
    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expectation,
        control_transfer_instruction_address,
        expectation.prefetched_control_transfer_cycles,
        StatusRestoringProgramCounterControlTransferSourcePreparation::SeedPrefetchedState(prefetched_prefetch_state),
    );
}

pub(in super::super) fn assert_thumb_branch_with_link_control_transfer_prefetch_behavior(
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

fn assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
) {
    let baseline_machine = build_machine(baseline_waitcnt);
    let prefetched_machine = build_machine(prefetched_waitcnt);

    assert_block_transfer_program_counter_control_transfer_refill(
        baseline_machine,
        expectation.instruction_execution_mode,
        expectation.instruction_address,
        expectation.opcode_bits,
        expectation.baseline_control_transfer_cycles,
        expectation.post_control_transfer_execution_mode,
        expectation.post_control_transfer_register_expectations,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation.register_index,
        expectation.target_register_expectation.value,
    );
    assert_block_transfer_program_counter_control_transfer_refill(
        prefetched_machine,
        expectation.instruction_execution_mode,
        expectation.instruction_address,
        expectation.opcode_bits,
        expectation.prefetched_control_transfer_cycles,
        expectation.post_control_transfer_execution_mode,
        expectation.post_control_transfer_register_expectations,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation.register_index,
        expectation.target_register_expectation.value,
    );
}

fn assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
) {
    let mut baseline_machine = build_machine(baseline_waitcnt);
    let mut prefetched_machine = build_machine(prefetched_waitcnt);

    assert_rom_boundary_block_transfer_program_counter_control_transfer_machine_behavior(
        &mut baseline_machine,
        expectation.baseline_control_transfer_cycles,
        expectation,
        RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation::None,
    );
    let prefetched_prefetch_state = expected_rom_boundary_prefetch_source_state(expectation.instruction_execution_mode, expectation.instruction_address);
    assert_rom_boundary_block_transfer_program_counter_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expectation.prefetched_control_transfer_cycles,
        expectation,
        RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation::SeedPrefetchedState(prefetched_prefetch_state),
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

fn expected_game_pak_prefetch_source_cycle_count(
    execution_mode: ArmExecutionMode,
    prefetched: bool,
) -> u32 {
    match (execution_mode, prefetched) {
        (ArmExecutionMode::Arm, false) => 14,
        (ArmExecutionMode::Arm, true) => 13,
        (ArmExecutionMode::Thumb, false) => 11,
        (ArmExecutionMode::Thumb, true) => 10,
    }
}

fn expected_rom_boundary_prefetch_source_state(
    execution_mode: ArmExecutionMode,
    control_transfer_instruction_address: u32,
) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match control_transfer_instruction_address {
        ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS | THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS => {
            expected_rom0_to_rom1_prefetch_source_state(execution_mode)
        }
        ARM_ROM1_TO_ROM2_CONTROL_TRANSFER_INSTRUCTION_ADDRESS | THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS => {
            expected_rom1_to_rom2_prefetch_source_state(execution_mode)
        }
        _ => unreachable!("unexpected ROM-boundary single-control-transfer source"),
    }
}

fn assert_status_restoring_program_counter_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
    control_transfer_instruction_address: u32,
    control_transfer_cycle_count: u32,
    source_preparation: StatusRestoringProgramCounterControlTransferSourcePreparation,
) {
    let expected_program_status_register = read_saved_program_status_register(machine);
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expected_program_status_register.execution_mode(), expectation.target_instruction_address);
    prepare_status_restoring_program_counter_control_transfer_source_state(machine, control_transfer_instruction_address, expectation, source_preparation);
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        control_transfer_instruction_address,
        expectation.control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_completed_status_restoring_program_counter_control_transfer_machine_behavior(
        machine,
        expected_program_status_register,
        expected_post_control_transfer_program_counter,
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

fn prepare_status_restoring_program_counter_control_transfer_source_state(
    machine: &mut GbaMachine,
    control_transfer_instruction_address: u32,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
    source_preparation: StatusRestoringProgramCounterControlTransferSourcePreparation,
) {
    match source_preparation {
        StatusRestoringProgramCounterControlTransferSourcePreparation::None => assert_game_pak_prefetch_state(machine, None),
        StatusRestoringProgramCounterControlTransferSourcePreparation::ExecuteSourceStep {
            source_cycle_count,
            post_source_prefetch_state,
        } => {
            assert_prefetch_source_step(machine, ArmExecutionMode::Arm, ARM_PREFETCH_SOURCE_OPCODE_BITS, source_cycle_count);
            assert_game_pak_prefetch_state(machine, post_source_prefetch_state);
        }
        StatusRestoringProgramCounterControlTransferSourcePreparation::SeedPrefetchedState(pre_control_transfer_prefetch_state) => {
            seed_rom_boundary_control_transfer_prefetch_machine(machine, pre_control_transfer_prefetch_state);
            assert_seeded_prefetched_status_restoring_control_transfer_source_state(
                machine,
                pre_control_transfer_prefetch_state,
                control_transfer_instruction_address,
                expectation,
            );
        }
    }
}

fn assert_seeded_prefetched_status_restoring_control_transfer_source_state(
    machine: &GbaMachine,
    pre_control_transfer_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    control_transfer_instruction_address: u32,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    assert_seeded_instruction_program_counter(machine, ArmExecutionMode::Arm, control_transfer_instruction_address);
    assert_game_pak_prefetch_state(machine, pre_control_transfer_prefetch_state);
    assert_saved_program_status_register(machine, expected_status_restoring_saved_program_status_register());
    if expectation.target_instruction_address != 0 {
        assert_register_expectation(
            machine,
            RegisterExpectation {
                register_index: 2,
                value: expectation.target_instruction_address + 1,
            },
        );
    }
}

fn prepare_rom_boundary_block_transfer_program_counter_control_transfer_source_state(
    machine: &mut GbaMachine,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
    source_preparation: RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation,
) {
    match source_preparation {
        RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation::None => assert_game_pak_prefetch_state(machine, None),
        RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation::SeedPrefetchedState(pre_control_transfer_prefetch_state) => {
            seed_rom_boundary_control_transfer_prefetch_machine(machine, pre_control_transfer_prefetch_state);
            assert_seeded_prefetched_block_transfer_program_counter_control_transfer_source_state(machine, pre_control_transfer_prefetch_state, expectation);
        }
    }
}

fn assert_seeded_prefetched_block_transfer_program_counter_control_transfer_source_state(
    machine: &GbaMachine,
    pre_control_transfer_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
) {
    assert_seeded_instruction_program_counter(machine, expectation.instruction_execution_mode, expectation.instruction_address);
    assert_game_pak_prefetch_state(machine, pre_control_transfer_prefetch_state);
    assert_register_expectation(machine, expected_block_transfer_source_register_expectation(expectation));
    if expectation.instruction_execution_mode == ArmExecutionMode::Arm
        && expectation.post_control_transfer_execution_mode == ArmExecutionMode::Thumb
        && expectation.target_register_expectation.register_index == 2
    {
        assert_saved_program_status_register(machine, expected_special_load_multiple_saved_program_status_register());
    } else {
        assert_missing_saved_program_status_register(machine);
    }
}

fn expected_block_transfer_source_register_expectation(expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>) -> RegisterExpectation {
    if expectation.instruction_execution_mode == ArmExecutionMode::Thumb
        && expectation
            .post_control_transfer_register_expectations
            .iter()
            .any(|(register_index, _)| *register_index == 13)
    {
        BLOCK_TRANSFER_SOURCE_STACK_POINTER_EXPECTATION
    } else {
        BLOCK_TRANSFER_SOURCE_BASE_REGISTER_EXPECTATION
    }
}

fn assert_seeded_instruction_program_counter(
    machine: &GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) {
    assert_program_counter(
        machine,
        instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2)),
    );
}

fn expected_status_restoring_saved_program_status_register() -> ArmProgramStatusRegister {
    let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
    saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
    saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
    saved_program_status_register.set_carry(true);
    saved_program_status_register
}

fn expected_special_load_multiple_saved_program_status_register() -> ArmProgramStatusRegister {
    let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
    saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
    saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
    saved_program_status_register
}

fn assert_rom_boundary_block_transfer_program_counter_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    control_transfer_cycle_count: u32,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
    source_preparation: RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation,
) {
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expectation.post_control_transfer_execution_mode, expectation.target_instruction_address);
    prepare_rom_boundary_block_transfer_program_counter_control_transfer_source_state(machine, expectation, source_preparation);
    assert_next_instruction_step(
        machine,
        expectation.instruction_execution_mode,
        expectation.instruction_address,
        expectation.opcode_bits,
        control_transfer_cycle_count,
    );
    assert_completed_block_transfer_program_counter_control_transfer_machine_behavior(machine, expected_post_control_transfer_program_counter, expectation);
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

fn assert_thumb_branch_with_link_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    branch_prefix_cycle_count: u32,
    branch_suffix_cycle_count: u32,
    post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_prefix_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter = expected_post_refill_program_counter(ArmExecutionMode::Thumb, expectation.target_instruction_address);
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
    let expected_post_control_transfer_program_counter = expected_post_refill_program_counter(ArmExecutionMode::Thumb, expectation.target_instruction_address);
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

fn assert_completed_status_restoring_program_counter_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    expected_program_status_register: ArmProgramStatusRegister,
    expected_post_control_transfer_program_counter: u32,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    assert_program_status_register(machine, expected_program_status_register);
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    assert_game_pak_prefetch_state(machine, None);
    assert_target_step(
        machine,
        expected_program_status_register.execution_mode(),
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

fn assert_completed_block_transfer_program_counter_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    expected_post_control_transfer_program_counter: u32,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
) {
    assert_execution_mode(machine, expectation.post_control_transfer_execution_mode);
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    for (register_index, register_value) in expectation.post_control_transfer_register_expectations {
        assert_register_expectation(
            machine,
            RegisterExpectation {
                register_index: *register_index,
                value: *register_value,
            },
        );
    }
    assert_game_pak_prefetch_state(machine, None);
    assert_target_step(
        machine,
        expectation.post_control_transfer_execution_mode,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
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

fn assert_prefetch_source_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
    cycle_count: u32,
) {
    assert_source_step(machine, execution_mode, opcode_bits, cycle_count, PREFETCH_SOURCE_REGISTER_EXPECTATION);
}

fn seed_rom_boundary_control_transfer_prefetch_machine(
    machine: &mut GbaMachine,
    pre_control_transfer_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) {
    machine.arm7tdmi_game_pak_prefetch_state = pre_control_transfer_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
}

fn assert_source_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
    cycle_count: u32,
    register_expectation: RegisterExpectation,
) {
    assert_next_instruction_step(machine, execution_mode, PREFETCH_SOURCE_INSTRUCTION_ADDRESS, opcode_bits, cycle_count);
    assert_register_expectation(machine, register_expectation);
}

fn assert_link_register_control_transfer_step(
    machine: &mut GbaMachine,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
    link_register_value: u32,
) {
    assert_next_instruction_step(machine, ArmExecutionMode::Thumb, instruction_address, opcode_bits, cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: link_register_value,
        },
    );
}

fn assert_target_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
    register_expectation: RegisterExpectation,
) {
    assert_next_instruction_step(machine, execution_mode, instruction_address, opcode_bits, cycle_count);
    assert_register_expectation(machine, register_expectation);
}

fn assert_program_counter(
    machine: &GbaMachine,
    expected_program_counter: u32,
) {
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_program_counter
    );
}

fn assert_execution_mode(
    machine: &GbaMachine,
    expected_execution_mode: ArmExecutionMode,
) {
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        expected_execution_mode
    );
}
