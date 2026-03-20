use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_register_expectation, expected_post_refill_program_counter,
};
use super::super::prefetch_scenarios::{ArmProgramCounterLoadWriteback, RegisterExpectation};

pub(super) use super::super::prefetch_scenarios::GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS;

pub(super) const ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
pub(super) const BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0000_0020;
pub(super) const GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
pub(super) const GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0A00_0020;
pub(super) const GAME_PAK_ROM2_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
pub(super) const GAME_PAK_ROM2_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0C00_0020;
pub(super) const PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS: u32 = 0xE3A0_3003;
pub(super) const GAME_PAK_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT: u32 = 6;
pub(super) const GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT: u32 = 10;
pub(super) const GAME_PAK_ROM2_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT: u32 = 4;
pub(super) const BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT: u32 = 1;
pub(super) const NON_ROM_BASELINE_WAITCNT: u16 = 0x0404;
pub(super) const NON_ROM_PREFETCHED_WAITCNT: u16 = 0x4404;
pub(super) const ROM0_TO_ROM1_BASELINE_WAITCNT: u16 = 0x0414;
pub(super) const ROM0_TO_ROM1_PREFETCHED_WAITCNT: u16 = 0x4414;
pub(super) const ROM1_TO_ROM2_BASELINE_WAITCNT: u16 = 0x0414;
pub(super) const ROM1_TO_ROM2_PREFETCHED_WAITCNT: u16 = 0x4414;

const PROGRAM_COUNTER_LOAD_BASE_REGISTER_INITIAL_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0100,
};
const PROGRAM_COUNTER_LOAD_BASE_WRITEBACK_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0104,
};
const PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };

pub(super) const SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation =
    ArmProgramCounterLoadPrefetchExpectation {
        baseline_load_cycle_count: 22,
        prefetched_load_cycle_count: 22,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
        target_cycle_count: GAME_PAK_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
        target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
    };
pub(super) const MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation = ArmProgramCounterLoadPrefetchExpectation {
    baseline_load_cycle_count: 11,
    prefetched_load_cycle_count: 11,
    target_instruction_address: BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
    target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
    target_cycle_count: BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
    target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
};
pub(super) const ROM0_TO_ROM1_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation =
    ArmProgramCounterLoadPrefetchExpectation {
        baseline_load_cycle_count: 28,
        prefetched_load_cycle_count: 23,
        target_instruction_address: GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
        target_cycle_count: GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
        target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
    };
pub(super) const ROM0_TO_ROM1_MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation =
    ArmProgramCounterLoadPrefetchExpectation {
        baseline_load_cycle_count: 10,
        prefetched_load_cycle_count: 5,
        target_instruction_address: BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
        target_cycle_count: BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
        target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
    };
pub(super) const ROM1_TO_ROM2_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation =
    ArmProgramCounterLoadPrefetchExpectation {
        baseline_load_cycle_count: 23,
        prefetched_load_cycle_count: 17,
        target_instruction_address: GAME_PAK_ROM2_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
        target_cycle_count: GAME_PAK_ROM2_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
        target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
    };
pub(super) const ROM1_TO_ROM2_MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation =
    ArmProgramCounterLoadPrefetchExpectation {
        baseline_load_cycle_count: 14,
        prefetched_load_cycle_count: 8,
        target_instruction_address: BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
        target_cycle_count: BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
        target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
    };

#[derive(Clone, Copy)]
pub(super) enum ArmProgramCounterLoadSourcePreparation {
    None,
    SeedPrefetchedState(Option<GbaMachineArm7tdmiGamePakPrefetchState>),
}

#[derive(Clone, Copy)]
pub(super) struct ArmProgramCounterLoadPrefetchExpectation {
    pub(super) baseline_load_cycle_count: u32,
    pub(super) prefetched_load_cycle_count: u32,
    pub(super) target_instruction_address: u32,
    pub(super) target_opcode_bits: u32,
    pub(super) target_cycle_count: u32,
    pub(super) target_register_expectation: RegisterExpectation,
}

pub(super) fn expected_rom0_to_rom1_prefetch_source_state() -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
        GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        3,
    ))
}

pub(super) fn expected_rom1_to_rom2_prefetch_source_state() -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
        GAME_PAK_ROM2_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        2,
    ))
}

pub(super) fn arm_program_counter_load_writeback_enabled(writeback: ArmProgramCounterLoadWriteback) -> bool {
    match writeback {
        ArmProgramCounterLoadWriteback::Disabled => false,
        ArmProgramCounterLoadWriteback::Enabled => true,
    }
}

pub(super) fn program_counter_load_base_writeback_expectation(writeback: ArmProgramCounterLoadWriteback) -> Option<RegisterExpectation> {
    match writeback {
        ArmProgramCounterLoadWriteback::Disabled => None,
        ArmProgramCounterLoadWriteback::Enabled => Some(PROGRAM_COUNTER_LOAD_BASE_WRITEBACK_EXPECTATION),
    }
}

pub(super) fn assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
    build_machine: impl Fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    instruction_address: u32,
    opcode_bits: u32,
    expectation: ArmProgramCounterLoadPrefetchExpectation,
    base_writeback_expectation: Option<RegisterExpectation>,
    source_preparation: ArmProgramCounterLoadSourcePreparation,
) {
    let mut baseline_machine = build_machine(baseline_waitcnt);
    assert_arm_program_counter_load_machine_behavior(
        &mut baseline_machine,
        None,
        instruction_address,
        opcode_bits,
        expectation.baseline_load_cycle_count,
        expectation,
        base_writeback_expectation,
    );

    let mut prefetched_machine = build_machine(prefetched_waitcnt);
    let pre_load_prefetch_state = prepare_prefetched_arm_program_counter_load_source_state(&mut prefetched_machine, instruction_address, source_preparation);
    assert_arm_program_counter_load_machine_behavior(
        &mut prefetched_machine,
        pre_load_prefetch_state,
        instruction_address,
        opcode_bits,
        expectation.prefetched_load_cycle_count,
        expectation,
        base_writeback_expectation,
    );
}

fn prepare_prefetched_arm_program_counter_load_source_state(
    machine: &mut GbaMachine,
    instruction_address: u32,
    source_preparation: ArmProgramCounterLoadSourcePreparation,
) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match source_preparation {
        ArmProgramCounterLoadSourcePreparation::None => None,
        ArmProgramCounterLoadSourcePreparation::SeedPrefetchedState(pre_load_prefetch_state) => {
            seed_prefetched_program_counter_load_machine(machine, pre_load_prefetch_state);
            assert_seeded_prefetched_program_counter_load_source_state(machine, instruction_address, pre_load_prefetch_state);
            pre_load_prefetch_state
        }
    }
}

fn assert_arm_program_counter_load_machine_behavior(
    machine: &mut GbaMachine,
    pre_load_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    instruction_address: u32,
    opcode_bits: u32,
    load_cycle_count: u32,
    expectation: ArmProgramCounterLoadPrefetchExpectation,
    base_writeback_expectation: Option<RegisterExpectation>,
) {
    assert_game_pak_prefetch_state(machine, pre_load_prefetch_state);
    assert_next_instruction_step(machine, ArmExecutionMode::Arm, instruction_address, opcode_bits, load_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_refill_program_counter(ArmExecutionMode::Arm, expectation.target_instruction_address)
    );
    assert_game_pak_prefetch_state(machine, None);
    if let Some(register_expectation) = base_writeback_expectation {
        assert_register_expectation(machine, register_expectation);
    }

    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
    );
    assert_register_expectation(machine, expectation.target_register_expectation);
}

fn assert_seeded_prefetched_program_counter_load_source_state(
    machine: &GbaMachine,
    instruction_address: u32,
    pre_load_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) {
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2))
    );
    assert_game_pak_prefetch_state(machine, pre_load_prefetch_state);
    assert_register_expectation(machine, PROGRAM_COUNTER_LOAD_BASE_REGISTER_INITIAL_EXPECTATION);
}

fn seed_prefetched_program_counter_load_machine(
    machine: &mut GbaMachine,
    pre_load_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) {
    machine.arm7tdmi_game_pak_prefetch_state = pre_load_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
}
