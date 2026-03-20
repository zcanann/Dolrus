use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{assert_next_instruction_step, assert_register_expectation};
use super::super::prefetch_scenarios::RegisterExpectation;

pub(in super::super) const GAME_PAK_BASELINE_WAITCNT: u16 = 0x0404;
pub(in super::super) const GAME_PAK_PREFETCHED_WAITCNT: u16 = 0x4404;
pub(in super::super) const ROM0_TO_ROM1_BASELINE_WAITCNT: u16 = 0x0414;
pub(in super::super) const ROM0_TO_ROM1_PREFETCHED_WAITCNT: u16 = 0x4414;
pub(in super::super) const ROM1_TO_ROM2_BASELINE_WAITCNT: u16 = 0x0414;
pub(in super::super) const ROM1_TO_ROM2_PREFETCHED_WAITCNT: u16 = 0x4414;

pub(in super::super) const PREFETCH_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
pub(in super::super) const ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
pub(in super::super) const ARM_ROM1_TO_ROM2_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
pub(in super::super) const ARM_STATUS_RESTORING_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
pub(in super::super) const THUMB_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
pub(in super::super) const THUMB_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
pub(in super::super) const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
pub(in super::super) const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
pub(in super::super) const THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
pub(in super::super) const THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
pub(in super::super) const ARM_PREFETCH_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
pub(in super::super) const THUMB_PREFETCH_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;

pub(in super::super) const PREFETCH_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
pub(in super::super) const BLOCK_TRANSFER_SOURCE_BASE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0100,
};
pub(in super::super) const BLOCK_TRANSFER_SOURCE_STACK_POINTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 13,
    value: 0x0300_0100,
};

pub(in super::super) fn expected_game_pak_prefetch_source_state(execution_mode: ArmExecutionMode) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match execution_mode {
        ArmExecutionMode::Arm => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 3)),
        ArmExecutionMode::Thumb => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3)),
    }
}

pub(in super::super) fn expected_thumb_branch_with_link_post_prefix_prefetch_state() -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2))
}

pub(in super::super) fn expected_rom0_to_rom1_prefetch_source_state(execution_mode: ArmExecutionMode) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match execution_mode {
        ArmExecutionMode::Arm => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFF8, 3)),
        ArmExecutionMode::Thumb => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3)),
    }
}

pub(in super::super) fn expected_rom1_to_rom2_prefetch_source_state(execution_mode: ArmExecutionMode) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    match execution_mode {
        ArmExecutionMode::Arm => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFF8, 2)),
        ArmExecutionMode::Thumb => Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)),
    }
}

pub(in super::super) fn expected_game_pak_prefetch_source_cycle_count(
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

pub(in super::super) fn expected_rom_boundary_prefetch_source_state(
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

pub(in super::super) fn assert_prefetch_source_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
    cycle_count: u32,
) {
    assert_source_step(machine, execution_mode, opcode_bits, cycle_count, PREFETCH_SOURCE_REGISTER_EXPECTATION);
}

pub(in super::super) fn seed_rom_boundary_control_transfer_prefetch_machine(
    machine: &mut GbaMachine,
    pre_control_transfer_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) {
    machine.arm7tdmi_game_pak_prefetch_state = pre_control_transfer_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
}

pub(in super::super) fn assert_source_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
    cycle_count: u32,
    register_expectation: RegisterExpectation,
) {
    assert_next_instruction_step(machine, execution_mode, PREFETCH_SOURCE_INSTRUCTION_ADDRESS, opcode_bits, cycle_count);
    assert_register_expectation(machine, register_expectation);
}

pub(in super::super) fn assert_link_register_control_transfer_step(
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

pub(in super::super) fn assert_target_step(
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

pub(in super::super) fn assert_seeded_instruction_program_counter(
    machine: &GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) {
    assert_program_counter(
        machine,
        instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2)),
    );
}

pub(in super::super) fn assert_program_counter(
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

pub(in super::super) fn assert_execution_mode(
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
