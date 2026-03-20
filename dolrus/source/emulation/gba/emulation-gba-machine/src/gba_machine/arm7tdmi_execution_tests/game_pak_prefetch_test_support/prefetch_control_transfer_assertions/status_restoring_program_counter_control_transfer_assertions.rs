use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::super::execution_test_support::{
    build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine,
};
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_program_status_register, assert_register_expectation,
    assert_saved_program_status_register, expected_post_refill_program_counter, read_saved_program_status_register,
};
use super::super::prefetch_scenarios::{
    GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario, GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario,
    GamePakStatusRestoringControlTransferPrefetchScenario, RegisterExpectation, StatusRestoringProgramCounterControlTransferPrefetchExpectation,
    arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation,
};

use super::shared_control_transfer_assertion_support::{
    ARM_PREFETCH_SOURCE_OPCODE_BITS, ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS, ARM_ROM1_TO_ROM2_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
    ARM_STATUS_RESTORING_CONTROL_TRANSFER_INSTRUCTION_ADDRESS, GAME_PAK_BASELINE_WAITCNT, GAME_PAK_PREFETCHED_WAITCNT, ROM0_TO_ROM1_BASELINE_WAITCNT,
    ROM0_TO_ROM1_PREFETCHED_WAITCNT, ROM1_TO_ROM2_BASELINE_WAITCNT, ROM1_TO_ROM2_PREFETCHED_WAITCNT, assert_prefetch_source_step, assert_program_counter,
    assert_seeded_instruction_program_counter, assert_target_step, expected_game_pak_prefetch_source_cycle_count, expected_game_pak_prefetch_source_state,
    expected_rom_boundary_prefetch_source_state, seed_rom_boundary_control_transfer_prefetch_machine,
};

#[derive(Clone, Copy)]
enum StatusRestoringProgramCounterControlTransferSourcePreparation {
    None,
    ExecuteSourceStep {
        source_cycle_count: u32,
        post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    },
    SeedPrefetchedState(Option<GbaMachineArm7tdmiGamePakPrefetchState>),
}

pub(in super::super::super) fn assert_game_pak_status_restoring_program_counter_control_transfer_prefetch_scenario(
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

pub(in super::super::super) fn assert_game_pak_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_scenario(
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

pub(in super::super::super) fn assert_game_pak_rom1_to_rom2_status_restoring_program_counter_control_transfer_prefetch_scenario(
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

fn expected_status_restoring_saved_program_status_register() -> ArmProgramStatusRegister {
    let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
    saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
    saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
    saved_program_status_register.set_carry(true);
    saved_program_status_register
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
