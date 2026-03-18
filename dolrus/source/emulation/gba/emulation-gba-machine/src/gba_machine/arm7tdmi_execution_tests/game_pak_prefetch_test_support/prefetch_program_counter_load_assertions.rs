use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::prefetch_assertion_support::{assert_next_instruction_step, assert_register_expectation, expected_post_refill_program_counter};
use super::prefetch_scenarios::{GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS, RegisterExpectation};

const ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0000_0020;
const GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0A00_0020;
const PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS: u32 = 0xE3A0_3003;
const GAME_PAK_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT: u32 = 6;
const GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT: u32 = 10;
const BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT: u32 = 1;
const PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };

const SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation = ArmProgramCounterLoadPrefetchExpectation {
    baseline_load_cycle_count: 22,
    prefetched_load_cycle_count: 22,
    target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
    target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
    target_cycle_count: GAME_PAK_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
    target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
};
const MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION: ArmProgramCounterLoadPrefetchExpectation = ArmProgramCounterLoadPrefetchExpectation {
    baseline_load_cycle_count: 11,
    prefetched_load_cycle_count: 11,
    target_instruction_address: BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
    target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
    target_cycle_count: BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
    target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
};

pub(in super::super) fn assert_arm_single_data_transfer_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
        None,
    );
}

pub(in super::super) fn assert_arm_single_data_transfer_program_counter_load_writeback_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
    base_writeback_expectation: RegisterExpectation,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
        Some(base_writeback_expectation),
    );
}

pub(in super::super) fn assert_arm_mode_three_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
        None,
    );
}

pub(in super::super) fn assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
    base_writeback_expectation: RegisterExpectation,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        ARM_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        MODE_THREE_PROGRAM_COUNTER_LOAD_PREFETCH_EXPECTATION,
        Some(base_writeback_expectation),
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
    baseline_load_cycle_count: u32,
    prefetched_load_cycle_count: u32,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        ArmProgramCounterLoadPrefetchExpectation {
            baseline_load_cycle_count,
            prefetched_load_cycle_count,
            target_instruction_address: GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
            target_cycle_count: GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
            target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
        },
        None,
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_single_data_transfer_program_counter_load_writeback_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
    baseline_load_cycle_count: u32,
    prefetched_load_cycle_count: u32,
    base_writeback_expectation: RegisterExpectation,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        ArmProgramCounterLoadPrefetchExpectation {
            baseline_load_cycle_count,
            prefetched_load_cycle_count,
            target_instruction_address: GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
            target_cycle_count: GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
            target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
        },
        Some(base_writeback_expectation),
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_mode_three_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        ArmProgramCounterLoadPrefetchExpectation {
            baseline_load_cycle_count: 10,
            prefetched_load_cycle_count: 8,
            target_instruction_address: BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
            target_cycle_count: BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
            target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
        },
        None,
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_mode_three_program_counter_load_writeback_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
    base_writeback_expectation: RegisterExpectation,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        GAME_PAK_ROM1_PROGRAM_COUNTER_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits,
        ArmProgramCounterLoadPrefetchExpectation {
            baseline_load_cycle_count: 10,
            prefetched_load_cycle_count: 8,
            target_instruction_address: BIOS_PROGRAM_COUNTER_LOAD_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: PROGRAM_COUNTER_LOAD_TARGET_OPCODE_BITS,
            target_cycle_count: BIOS_PROGRAM_COUNTER_LOAD_TARGET_CYCLE_COUNT,
            target_register_expectation: PROGRAM_COUNTER_LOAD_TARGET_REGISTER_EXPECTATION,
        },
        Some(base_writeback_expectation),
    );
}

#[derive(Clone, Copy)]
struct ArmProgramCounterLoadPrefetchExpectation {
    baseline_load_cycle_count: u32,
    prefetched_load_cycle_count: u32,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
}

fn assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
    baseline_machine: &mut GbaMachine,
    prefetched_machine: &mut GbaMachine,
    instruction_address: u32,
    opcode_bits: u32,
    expectation: ArmProgramCounterLoadPrefetchExpectation,
    base_writeback_expectation: Option<RegisterExpectation>,
) {
    assert_arm_program_counter_load_machine_behavior(
        baseline_machine,
        instruction_address,
        opcode_bits,
        expectation.baseline_load_cycle_count,
        expectation,
        base_writeback_expectation,
    );
    assert_arm_program_counter_load_machine_behavior(
        prefetched_machine,
        instruction_address,
        opcode_bits,
        expectation.prefetched_load_cycle_count,
        expectation,
        base_writeback_expectation,
    );
}

fn assert_arm_program_counter_load_machine_behavior(
    machine: &mut GbaMachine,
    instruction_address: u32,
    opcode_bits: u32,
    load_cycle_count: u32,
    expectation: ArmProgramCounterLoadPrefetchExpectation,
    base_writeback_expectation: Option<RegisterExpectation>,
) {
    assert_next_instruction_step(machine, ArmExecutionMode::Arm, instruction_address, opcode_bits, load_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_refill_program_counter(ArmExecutionMode::Arm, expectation.target_instruction_address)
    );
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
