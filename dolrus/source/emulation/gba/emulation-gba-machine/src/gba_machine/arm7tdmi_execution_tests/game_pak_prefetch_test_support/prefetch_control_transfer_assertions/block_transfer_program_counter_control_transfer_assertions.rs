use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::super::control_transfer_test_assertions::assert_block_transfer_program_counter_control_transfer_refill;
use super::super::super::execution_test_support::{
    build_arm_game_pak_empty_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine,
    build_thumb_game_pak_empty_load_multiple_program_counter_prefetch_test_machine, build_thumb_game_pak_pop_program_counter_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_pop_program_counter_prefetch_test_machine,
};
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_missing_saved_program_status_register, assert_next_instruction_step, assert_program_status_register,
    assert_register_expectation, assert_saved_program_status_register, expected_post_refill_program_counter,
};
use super::super::prefetch_scenarios::{
    BlockTransferProgramCounterControlTransferPrefetchExpectation, GamePakBlockTransferControlTransferPrefetchScenario,
    GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario, GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario, RegisterExpectation,
    arm_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    thumb_empty_load_multiple_program_counter_control_transfer_prefetch_expectation, thumb_pop_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_pop_program_counter_control_transfer_prefetch_expectation,
};

use super::shared_control_transfer_assertion_support::{
    BLOCK_TRANSFER_SOURCE_BASE_REGISTER_EXPECTATION, BLOCK_TRANSFER_SOURCE_STACK_POINTER_EXPECTATION, GAME_PAK_BASELINE_WAITCNT, GAME_PAK_PREFETCHED_WAITCNT,
    ROM0_TO_ROM1_BASELINE_WAITCNT, ROM0_TO_ROM1_PREFETCHED_WAITCNT, ROM1_TO_ROM2_BASELINE_WAITCNT, ROM1_TO_ROM2_PREFETCHED_WAITCNT, assert_execution_mode,
    assert_program_counter, assert_seeded_instruction_program_counter, assert_target_step, expected_rom_boundary_prefetch_source_state,
    seed_rom_boundary_control_transfer_prefetch_machine,
};

#[derive(Clone, Copy)]
enum RomBoundaryBlockTransferProgramCounterControlTransferSourcePreparation {
    None,
    SeedPrefetchedState(Option<GbaMachineArm7tdmiGamePakPrefetchState>),
}

pub(in super::super::super) fn assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
    scenario: GamePakBlockTransferControlTransferPrefetchScenario
) {
    match scenario {
        GamePakBlockTransferControlTransferPrefetchScenario::ArmEmptyLoadMultipleProgramCounter => {
            assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_empty_load_multiple_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                arm_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(37, 36),
            )
        }
        GamePakBlockTransferControlTransferPrefetchScenario::ArmEmptySpecialLoadMultipleProgramCounter => {
            assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_empty_special_load_multiple_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                arm_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation(31, 30),
            )
        }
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
        GamePakBlockTransferControlTransferPrefetchScenario::ThumbEmptyLoadMultipleProgramCounter => {
            assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_thumb_game_pak_empty_load_multiple_program_counter_prefetch_test_machine,
                GAME_PAK_BASELINE_WAITCNT,
                GAME_PAK_PREFETCHED_WAITCNT,
                thumb_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(28, 27),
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

pub(in super::super::super) fn assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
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
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmEmptySpecialLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom0_to_rom1_empty_special_load_multiple_program_counter_prefetch_test_machine,
                ROM0_TO_ROM1_BASELINE_WAITCNT,
                ROM0_TO_ROM1_PREFETCHED_WAITCNT,
                arm_rom0_to_rom1_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation(33, 30),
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

pub(in super::super::super) fn assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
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
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmEmptySpecialLoadMultipleProgramCounter => {
            assert_rom_boundary_block_transfer_program_counter_control_transfer_prefetch_behavior(
                build_arm_game_pak_rom1_to_rom2_empty_special_load_multiple_program_counter_prefetch_test_machine,
                ROM1_TO_ROM2_BASELINE_WAITCNT,
                ROM1_TO_ROM2_PREFETCHED_WAITCNT,
                arm_rom1_to_rom2_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation(34, 25),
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

fn assert_completed_block_transfer_program_counter_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    expected_post_control_transfer_program_counter: u32,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
) {
    let expected_restored_program_status_register = expected_status_restoring_block_transfer_program_status_register(expectation);

    assert_execution_mode(machine, expectation.post_control_transfer_execution_mode);
    if let Some(expected_program_status_register) = expected_restored_program_status_register {
        assert_program_status_register(machine, expected_program_status_register);
        assert_missing_saved_program_status_register(machine);
    }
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

fn expected_status_restoring_block_transfer_program_status_register(
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>
) -> Option<ArmProgramStatusRegister> {
    if expectation.instruction_execution_mode == ArmExecutionMode::Arm
        && expectation.post_control_transfer_execution_mode == ArmExecutionMode::Thumb
        && expectation.target_register_expectation.register_index == 2
    {
        Some(expected_special_load_multiple_saved_program_status_register())
    } else {
        None
    }
}
