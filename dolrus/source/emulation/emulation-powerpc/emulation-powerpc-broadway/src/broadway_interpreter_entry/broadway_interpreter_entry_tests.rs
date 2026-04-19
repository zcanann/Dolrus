use std::{cell::RefCell, collections::BTreeMap};

use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcFixedPointExceptionRegister, PowerPcPrivilegeLevel};
use emulation_powerpc_interpreter::{
    InterpreterStepBudget, InterpreterStopReason, POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_DECREMENTER_VECTOR_ADDRESS,
    POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_PROGRAM_VECTOR_ADDRESS,
    POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX, PowerPcInterpreterRunOutcome,
};

use crate::{BroadwayExecutionState, BroadwayMemoryAccess, execute_broadway_instructions};

use super::broadway_decoder::{
    POWERPC_COMPARE_LOGICAL_SECONDARY_OPCODE, POWERPC_COMPARE_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_AND_COMPLEMENT_SECONDARY_OPCODE,
    POWERPC_CONDITION_REGISTER_AND_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_EQUIVALENT_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_NAND_SECONDARY_OPCODE,
    POWERPC_CONDITION_REGISTER_NOR_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_OR_COMPLEMENT_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_OR_SECONDARY_OPCODE,
    POWERPC_CONDITION_REGISTER_XOR_SECONDARY_OPCODE, POWERPC_EIEIO_SECONDARY_OPCODE, POWERPC_ISYNC_SECONDARY_OPCODE,
    POWERPC_MOVE_CONDITION_REGISTER_FIELD_SECONDARY_OPCODE, POWERPC_MOVE_FROM_CONDITION_REGISTER_SECONDARY_OPCODE,
    POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE, POWERPC_MOVE_TO_CONDITION_REGISTER_FIELDS_SECONDARY_OPCODE,
    POWERPC_MOVE_TO_CONDITION_REGISTER_FROM_FIXED_POINT_EXCEPTION_REGISTER_SECONDARY_OPCODE, POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE,
    POWERPC_OR_SECONDARY_OPCODE, POWERPC_PRIMARY_OPCODE_ADDI, POWERPC_PRIMARY_OPCODE_ADDIS, POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_IMMEDIATE,
    POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER, POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE, POWERPC_PRIMARY_OPCODE_COMPARE_IMMEDIATE,
    POWERPC_PRIMARY_OPCODE_EXTENDED, POWERPC_PRIMARY_OPCODE_LBZ, POWERPC_PRIMARY_OPCODE_LBZU, POWERPC_PRIMARY_OPCODE_LHZ, POWERPC_PRIMARY_OPCODE_LHZU,
    POWERPC_PRIMARY_OPCODE_LWZ, POWERPC_PRIMARY_OPCODE_LWZU, POWERPC_PRIMARY_OPCODE_ORI, POWERPC_PRIMARY_OPCODE_ORIS, POWERPC_PRIMARY_OPCODE_STB,
    POWERPC_PRIMARY_OPCODE_STBU, POWERPC_PRIMARY_OPCODE_STH, POWERPC_PRIMARY_OPCODE_STHU, POWERPC_PRIMARY_OPCODE_STW, POWERPC_PRIMARY_OPCODE_STWU,
    POWERPC_PRIMARY_OPCODE_SYSTEM_CALL, POWERPC_RETURN_FROM_INTERRUPT_SECONDARY_OPCODE, POWERPC_SYNC_SECONDARY_OPCODE,
};

#[test]
fn exhausts_the_budget_without_touching_state_when_zero_instructions_are_requested() {
    let original_execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0x8000_3200,
        0x8000_3100,
    );
    let mut execution_state = original_execution_state.clone();
    let mut memory_access = TestBroadwayMemoryAccess::default();

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(0), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(0, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state, original_execution_state);
}

#[test]
fn executes_relative_branch_immediate_and_records_link_register_when_requested() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_branch_immediate_instruction(0x20, false, true))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.program_counter(), 0x8000_3120);
    assert_eq!(execution_state.link_register(), 0x8000_3104);
}

#[test]
fn executes_add_immediate_with_zero_base_and_signed_immediates() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_add_immediate_instruction(5, 0, -4))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0xFFFF_FFFC);
    assert_eq!(execution_state.program_counter(), 0x8000_3104);
    assert_eq!(execution_state.link_register(), 0);
}

#[test]
fn executes_addis_ori_and_oris_sequences_while_advancing_the_program_counter() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_addis_instruction(1, 0, 0x816F_u16 as i16)),
        (0x8000_3104, encode_or_immediate_instruction(1, 1, 0xFFF0)),
        (0x8000_3108, encode_add_immediate_instruction(3, 1, 0x10)),
        (0x8000_310C, encode_or_immediate_shifted_instruction(3, 4, 0x0001)),
        (0x8000_3110, encode_or_immediate_instruction(4, 4, 0x2345)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(5), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(5, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8170_0000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8171_2345);
    assert_eq!(execution_state.program_counter(), 0x8000_3114);
    assert_eq!(execution_state.link_register(), 0);
}

#[test]
fn executes_compare_immediate_and_conditional_branch_immediate_sequences() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 1;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_compare_immediate_instruction(0, 4, 0)),
        (0x8000_3104, encode_branch_conditional_instruction(4, 2, 0xC, false, false)),
        (0x8000_3108, encode_add_immediate_instruction(5, 0, 0x1111)),
        (0x8000_3110, encode_add_immediate_instruction(5, 0, 0x2222)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(3), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x4000_0000);
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0x2222);
    assert_eq!(execution_state.program_counter(), 0x8000_3114);
}

#[test]
fn executes_signed_and_logical_register_compare_sequences() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_FFFF;
            general_purpose_registers[5] = 0;
            general_purpose_registers[6] = 0xFFFF_FFFF;
            general_purpose_registers[7] = 0;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_compare_instruction(0, 4, 5)),
        (0x8000_3104, encode_compare_logical_instruction(1, 6, 7)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x8400_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_move_from_condition_register_after_compare_updates() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 1;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_compare_immediate_instruction(0, 4, 0)),
        (0x8000_3104, encode_move_from_condition_register_instruction(9)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x4000_0000);
    assert_eq!(execution_state.general_purpose_register(9).unwrap(), 0x4000_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_move_to_condition_register_fields_with_a_sparse_mask() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[6] = 0x1234_5678;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_condition_register(0xA0B0_C0D0);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_move_to_condition_register_fields_instruction(6, 0xA4))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x1030_C6D0);
    assert_eq!(execution_state.general_purpose_register(6).unwrap(), 0x1234_5678);
    assert_eq!(execution_state.program_counter(), 0x8000_3104);
}

#[test]
fn executes_move_condition_register_field_between_nonzero_fields() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_condition_register(0x1234_5678);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_move_condition_register_field_instruction(5, 1))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x1234_5278);
    assert_eq!(execution_state.program_counter(), 0x8000_3104);
}

#[test]
fn executes_condition_register_logical_instruction_sequences() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_condition_register(0x00A5_0000);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_condition_register_logical_instruction(0, 8, 9, POWERPC_CONDITION_REGISTER_AND_SECONDARY_OPCODE),
        ),
        (
            0x8000_3104,
            encode_condition_register_logical_instruction(1, 8, 9, POWERPC_CONDITION_REGISTER_AND_COMPLEMENT_SECONDARY_OPCODE),
        ),
        (
            0x8000_3108,
            encode_condition_register_logical_instruction(2, 9, 11, POWERPC_CONDITION_REGISTER_EQUIVALENT_SECONDARY_OPCODE),
        ),
        (
            0x8000_310C,
            encode_condition_register_logical_instruction(3, 10, 13, POWERPC_CONDITION_REGISTER_NAND_SECONDARY_OPCODE),
        ),
        (
            0x8000_3110,
            encode_condition_register_logical_instruction(4, 11, 12, POWERPC_CONDITION_REGISTER_NOR_SECONDARY_OPCODE),
        ),
        (
            0x8000_3114,
            encode_condition_register_logical_instruction(5, 9, 13, POWERPC_CONDITION_REGISTER_OR_SECONDARY_OPCODE),
        ),
        (
            0x8000_3118,
            encode_condition_register_logical_instruction(6, 13, 14, POWERPC_CONDITION_REGISTER_OR_COMPLEMENT_SECONDARY_OPCODE),
        ),
        (
            0x8000_311C,
            encode_condition_register_logical_instruction(7, 8, 10, POWERPC_CONDITION_REGISTER_XOR_SECONDARY_OPCODE),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(8), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(8, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x6EA5_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3120);
}

#[test]
fn executes_ctr_controlled_conditional_branch_immediate_sequences() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_count_register(2);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_branch_conditional_instruction(16, 0, 0x8, false, false)),
        (0x8000_3108, encode_add_immediate_instruction(7, 0, 0x1234)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.count_register(), 1);
    assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x1234);
    assert_eq!(execution_state.program_counter(), 0x8000_310C);
}

#[test]
fn executes_logical_or_between_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[6] = 0x8171_0000;
            general_purpose_registers[7] = 0x0000_2345;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_logical_or_instruction(6, 11, 7, false))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(11).unwrap(), 0x8171_2345);
    assert_eq!(execution_state.program_counter(), 0x8000_3104);
    assert_eq!(execution_state.link_register(), 0);
}

#[test]
fn executes_link_register_special_purpose_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0001;
            general_purpose_registers
        },
        0x8123_4567,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.link_register(), 0x9000_0001);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_count_register_special_purpose_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0001;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x9000_0001);
    assert_eq!(execution_state.count_register(), 0x9000_0001);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_decrementer_special_purpose_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0016;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_decrementer(0x8123_4567);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.decrementer(), 0x9000_0015);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_processor_version_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_from_special_purpose_register_instruction(12, POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0008_7000);
    assert_eq!(execution_state.program_counter(), 0x8000_3104);
}

#[test]
fn executes_sdr1_special_purpose_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x5678_0000;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_sdr1(0x1234_0000);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x1234_0000);
    assert_eq!(execution_state.sdr1(), 0x5678_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_segment_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xF000_000F;
            general_purpose_registers[8] = 0xA123_4567;
            general_purpose_registers[9] = 0x2000_0000;
            general_purpose_registers[10] = 0x9000_0002;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_segment_register(5, 0x8123_4567).unwrap();
    execution_state.set_segment_register(10, 0x1234_000A).unwrap();
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_move_from_segment_register_instruction(12, 5)),
        (0x8000_3104, encode_move_to_segment_register_instruction(4, 15)),
        (0x8000_3108, encode_move_from_indexed_segment_register_instruction(13, 8)),
        (0x8000_310C, encode_move_to_indexed_segment_register_instruction(10, 9)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(4), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x1234_000A);
    assert_eq!(execution_state.segment_register(2).unwrap(), 0x9000_0002);
    assert_eq!(execution_state.segment_register(15).unwrap(), 0xF000_000F);
    assert_eq!(execution_state.program_counter(), 0x8000_3110);
}

#[test]
fn executes_hid_special_purpose_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_FFFF;
            general_purpose_registers[5] = 0x1234_5678;
            general_purpose_registers[6] = 0xABCD_0000;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_hid2_register(0xEA55_0000);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3108,
            encode_move_from_special_purpose_register_instruction(14, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_310C,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3110,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3114,
            encode_move_to_special_purpose_register_instruction(6, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(6), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(6, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0011_C664);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x8000_0000);
    assert_eq!(execution_state.general_purpose_register(14).unwrap(), 0xEA55_0000);
    assert_eq!(execution_state.hid0_register(), 0xFFFF_F7FF);
    assert_eq!(execution_state.hid1_register(), 0x1000_0000);
    assert_eq!(execution_state.hid2_register(), 0xAACD_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3118);
}

#[test]
fn executes_fixed_point_exception_register_special_purpose_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xE000_0042;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_fixed_point_exception_register(PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0xA000_0012);
    assert_eq!(
        execution_state.fixed_point_exception_register(),
        PowerPcFixedPointExceptionRegister::new(true, true, true, 0x42)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_srr_special_purpose_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8000_31A8;
            general_purpose_registers[5] = 0x0000_4030;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3108,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_310C,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(4), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_31A8);
    assert_eq!(execution_state.srr1(), 0x0000_4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8000_31A8);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0000_4030);
    assert_eq!(execution_state.program_counter(), 0x8000_3110);
}

#[test]
fn executes_sprg_special_purpose_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0001;
            general_purpose_registers[5] = 0x9000_0002;
            general_purpose_registers[6] = 0x9000_0003;
            general_purpose_registers[7] = 0x9000_0004;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_sprg_register(0, 0x8123_4560).unwrap();
    execution_state.set_sprg_register(1, 0x8123_4564).unwrap();
    execution_state.set_sprg_register(2, 0x8123_4568).unwrap();
    execution_state.set_sprg_register(3, 0x8123_456C).unwrap();
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3108,
            encode_move_from_special_purpose_register_instruction(14, POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_310C,
            encode_move_from_special_purpose_register_instruction(15, POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3110,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3114,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3118,
            encode_move_to_special_purpose_register_instruction(6, POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_311C,
            encode_move_to_special_purpose_register_instruction(7, POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(8), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(8, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4560);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x8123_4564);
    assert_eq!(execution_state.general_purpose_register(14).unwrap(), 0x8123_4568);
    assert_eq!(execution_state.general_purpose_register(15).unwrap(), 0x8123_456C);
    assert_eq!(execution_state.sprg_register(0).unwrap(), 0x9000_0001);
    assert_eq!(execution_state.sprg_register(1).unwrap(), 0x9000_0002);
    assert_eq!(execution_state.sprg_register(2).unwrap(), 0x9000_0003);
    assert_eq!(execution_state.sprg_register(3).unwrap(), 0x9000_0004);
    assert_eq!(execution_state.program_counter(), 0x8000_3120);
}

#[test]
fn executes_block_address_translation_special_purpose_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_1FFE;
            general_purpose_registers[5] = 0x0000_0002;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_bat_register(0, 0x8123_1FFE).unwrap();
    execution_state.set_bat_register(15, 0x0123_0002).unwrap();
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3108,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_310C,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(4), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_1FFE);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0123_0002);
    assert_eq!(execution_state.bat_register(0).unwrap(), 0x9000_1FFE);
    assert_eq!(execution_state.bat_register(15).unwrap(), 0x0000_0002);
    assert_eq!(execution_state.program_counter(), 0x8000_3110);
}

#[test]
fn executes_time_base_special_purpose_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0001;
            general_purpose_registers[5] = 0x0000_0002;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (
            0x8000_3100,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3104,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3108,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_310C,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(4), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0123_4567);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x89AB_CDF0);
    assert_eq!(execution_state.time_base(), 0x9000_0001_0000_0003);
    assert_eq!(execution_state.program_counter(), 0x8000_3110);
}

#[test]
fn advances_time_base_and_decrementer_after_each_retired_instruction() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_decrementer(5);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_add_immediate_instruction(4, 0, 1)),
        (0x8000_3104, encode_add_immediate_instruction(5, 4, 2)),
        (0x8000_3108, encode_or_immediate_instruction(5, 6, 0x0004)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(3), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 1);
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 3);
    assert_eq!(execution_state.general_purpose_register(6).unwrap(), 7);
    assert_eq!(execution_state.decrementer(), 2);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDF2);
    assert_eq!(execution_state.program_counter(), 0x8000_310C);
}

#[test]
fn takes_decrementer_exception_after_the_decrementer_underflows_on_a_retired_instruction() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new_with_external_interrupt_enabled(PowerPcPrivilegeLevel::User, true, true, true),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_decrementer(0);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_add_immediate_instruction(4, 0, 1))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 1);
    assert_eq!(execution_state.decrementer(), u32::MAX);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDF0);
    assert_eq!(execution_state.srr0(), 0x8000_3104);
    assert_eq!(execution_state.srr1(), 0xC030);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_DECREMENTER_VECTOR_ADDRESS);
}

#[test]
fn executes_move_to_condition_register_from_fixed_point_exception_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_condition_register(0x1234_5678);
    execution_state.set_fixed_point_exception_register(PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_move_condition_register_from_fixed_point_exception_register_instruction(5)),
        (
            0x8000_3104,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x1234_5A78);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0000_0012);
    assert_eq!(
        execution_state.fixed_point_exception_register(),
        PowerPcFixedPointExceptionRegister::new(false, false, false, 0x12)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
}

#[test]
fn executes_synchronization_barriers_as_pc_advancing_no_ops() {
    let original_execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x1234_5678;
            general_purpose_registers
        },
        0x8123_4567,
        0x8000_3100,
    );
    let mut execution_state = original_execution_state.clone();
    execution_state.set_condition_register(0xA5A5_0000);
    execution_state.set_count_register(0x9000_0001);
    let mut expected_execution_state = execution_state.clone();
    expected_execution_state.set_program_counter(0x8000_310C);
    expected_execution_state.set_decrementer(0xFFFF_FFFD);
    expected_execution_state.set_pending_decrementer_exception(true);
    expected_execution_state.set_time_base(3);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_isync_instruction()),
        (0x8000_3104, encode_sync_instruction()),
        (0x8000_3108, encode_eieio_instruction()),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(3), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state, expected_execution_state);
    assert!(memory_access.writes().is_empty());
    assert!(memory_access.byte_writes().is_empty());
    assert!(memory_access.halfword_writes().is_empty());
}

#[test]
fn executes_absolute_branch_immediate_targets() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_branch_immediate_instruction(0x0000_1240, true, false))]);

    execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(execution_state.program_counter(), 0x0000_1240);
    assert_eq!(execution_state.link_register(), 0);
}

#[test]
fn executes_unconditional_branch_to_link_register_and_clears_the_alignment_bits() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0x8123_4567,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x4E80_0020)]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.program_counter(), 0x8123_4564);
    assert_eq!(execution_state.link_register(), 0x8123_4567);
}

#[test]
fn executes_unconditional_branch_to_count_register_and_clears_the_alignment_bits() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0x1111_2222,
        0x8000_3100,
    );
    execution_state.set_count_register(0x8123_4567);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x4E80_0420)]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.program_counter(), 0x8123_4564);
    assert_eq!(execution_state.count_register(), 0x8123_4567);
    assert_eq!(execution_state.link_register(), 0x1111_2222);
}

#[test]
fn executes_conditional_branch_to_link_register_when_the_condition_register_matches() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0x8123_4560,
        0x8000_3100,
    );
    execution_state.set_condition_register(0);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x4C82_0020)]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.program_counter(), 0x8123_4560);
}

#[test]
fn executes_conditional_branch_to_count_register_when_the_condition_register_matches() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_count_register(0x8123_4560);
    execution_state.set_condition_register(0);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x4C82_0420)]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.program_counter(), 0x8123_4560);
}

#[test]
fn rejects_branch_to_count_register_forms_that_attempt_to_decrement_ctr() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_count_register(0x8123_4560);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x4C02_0420)]);

    let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

    assert_eq!(
        execution_error.message(),
        "broadway interpreter cannot execute branch-to-count opcode 0x4C020420 at 0x80003100 because decrement-and-test CTR forms are invalid for bcctr"
    );
}

#[test]
fn rejects_unmodeled_special_purpose_register_moves_until_more_sprs_are_supported() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_move_from_special_purpose_register_instruction(4, 10))]);

    let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

    assert_eq!(
        execution_error.message(),
        "broadway interpreter only supports fixed-point exception register, count-register, DAR, DSISR, decrementer, link-register, IBAT0-3/DBAT0-3, HID0/HID1/HID2, PVR, SDR1, SPRG0-3, SRR0/SRR1, and TBL/TBU special-purpose register moves today but received opcode 0x7C8A02A6 at 0x80003100"
    );
}

#[test]
fn executes_machine_state_register_moves_through_general_purpose_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_0030;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_move_from_machine_state_register_instruction(12)),
        (0x8000_3104, encode_move_to_machine_state_register_instruction(4)),
        (0x8000_3108, encode_move_from_machine_state_register_instruction(13)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(3), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0010);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0030);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_310C);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_machine_state_register() {
    let mut execution_state = BroadwayExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false), [0; 32], 0, 0x8000_3100);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_move_from_machine_state_register_instruction(12))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4020);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_machine_state_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_4020;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_move_to_machine_state_register_instruction(4))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4010);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0xFFFF_4020);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_srr_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), [0; 32], 0, 0x8000_3100);
    execution_state.set_srr0(0xDEAD_BEEF);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_from_special_purpose_register_instruction(12, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_srr_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8123_4567;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_srr1(0xCAFE_BABE);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_to_special_purpose_register_instruction(4, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8123_4567);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_sprg_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), [0; 32], 0, 0x8000_3100);
    execution_state.set_sprg_register(0, 0x8123_4560).unwrap();
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_from_special_purpose_register_instruction(12, POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(execution_state.sprg_register(0).unwrap(), 0x8123_4560);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_instruction_bat_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8123_4567;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_bat_register(0, 0xCAFE_BABE).unwrap();
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_to_special_purpose_register_instruction(4, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.bat_register(0).unwrap(), 0xCAFE_BABE);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_decrementer_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8123_4567;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_decrementer(0xCAFE_BABE);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_to_special_purpose_register_instruction(4, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.decrementer(), 0xCAFE_BABD);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_sdr1_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), [0; 32], 0, 0x8000_3100);
    execution_state.set_sdr1(0x1234_0000);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_from_special_purpose_register_instruction(12, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(execution_state.sdr1(), 0x1234_0000);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_indexed_segment_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[8] = 0x3000_0000;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_segment_register(3, 0x8123_4567).unwrap();
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_move_from_indexed_segment_register_instruction(12, 8))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(execution_state.segment_register(3).unwrap(), 0x8123_4567);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_sprg_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8123_4567;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    execution_state.set_sprg_register(1, 0xCAFE_BABE).unwrap();
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_to_special_purpose_register_instruction(4, POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.sprg_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_time_base_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), [0; 32], 0, 0x8000_3100);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_from_special_purpose_register_instruction(12, POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDF0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_processor_version_special_purpose_register() {
    let mut execution_state = BroadwayExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), [0; 32], 0, 0x8000_3100);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(
        0x8000_3100,
        encode_move_from_special_purpose_register_instruction(12, POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
    )]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_return_from_interrupt() {
    let mut execution_state = BroadwayExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), [0; 32], 0, 0x8000_3100);
    execution_state.set_srr0(0x8123_4567);
    execution_state.set_srr1(0xFFFF_4030);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_return_from_interrupt_instruction())]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3100);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn executes_return_from_interrupt_with_srr_restoration() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_srr0(0x8123_4567);
    execution_state.set_srr1(0xFFFF_4030);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_return_from_interrupt_instruction()),
        (
            0x8000_3104,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_3108,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
    );
    assert_eq!(execution_state.program_counter(), 0x8123_4564);
}

#[test]
fn takes_a_latched_decrementer_exception_immediately_after_return_from_interrupt_restores_external_interrupts() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    execution_state.set_decrementer(0x8000_0010);
    execution_state.set_pending_decrementer_exception(true);
    execution_state.set_srr0(0x8123_4567);
    execution_state.set_srr1(0xFFFF_C030);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_return_from_interrupt_instruction())]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.decrementer(), 0x8000_000F);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDF0);
    assert_eq!(execution_state.srr0(), 0x8123_4564);
    assert_eq!(execution_state.srr1(), 0xC030);
    assert!(!execution_state.pending_decrementer_exception());
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_DECREMENTER_VECTOR_ADDRESS);
}

#[test]
fn executes_system_call_with_srr_capture_and_low_memory_vector_entry() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
        [0; 32],
        0x8123_4567,
        0x8000_3100,
    );
    execution_state.set_srr0(0xDEAD_BEEF);
    execution_state.set_srr1(0xCAFE_BABE);
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_system_call_instruction()),
        (
            0x8000_0C00,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (
            0x8000_0C04,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        ),
        (0x8000_0C08, encode_move_from_machine_state_register_instruction(14)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(4), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3104);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8000_3104);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(14).unwrap(), 0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_0C0C);
}

#[test]
fn executes_record_form_logical_or_and_updates_condition_register_zero() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_logical_or_instruction(6, 11, 7, true))]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(11).unwrap(), 0);
    assert_eq!(execution_state.condition_register(), 0x2000_0000);
}

#[test]
fn rejects_unsupported_opcodes_with_the_current_instruction_address() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x1011_1213)]);

    let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

    assert_eq!(
        execution_error.message(),
        "broadway interpreter does not yet implement opcode 0x10111213 at 0x80003100"
    );
}

#[test]
fn executes_store_and_load_word_sequences_through_the_memory_access_surface() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8171_2345;
            general_purpose_registers[6] = 0x8000_3200;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_store_word_instruction(4, 6, 0)),
        (0x8000_3104, encode_load_word_and_zero_instruction(7, 6, 0)),
        (0x8000_3200, 0x2021_2223),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x8171_2345);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
    assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x8171_2345);
    assert_eq!(memory_access.writes(), &[(0x8000_3200, 0x8171_2345)]);
}

#[test]
fn executes_store_and_load_byte_sequences_through_the_memory_access_surface() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_FFA5;
            general_purpose_registers[6] = 0x8000_3200;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_store_byte_instruction(4, 6, 1)),
        (0x8000_3104, encode_load_byte_and_zero_instruction(7, 6, 1)),
        (0x8000_3200, 0x1020_3040),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x0000_00A5);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
    assert_eq!(memory_access.read_byte(0x8000_3201).unwrap(), 0xA5);
    assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x10A5_3040);
    assert_eq!(memory_access.byte_writes(), &[(0x8000_3201, 0xA5)]);
}

#[test]
fn executes_store_and_load_halfword_sequences_through_the_memory_access_surface() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x1234_EF01;
            general_purpose_registers[6] = 0x8000_3200;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_store_halfword_instruction(4, 6, 2)),
        (0x8000_3104, encode_load_halfword_and_zero_instruction(7, 6, 2)),
        (0x8000_3200, 0x1020_3040),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x0000_EF01);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
    assert_eq!(memory_access.read_halfword(0x8000_3202).unwrap(), 0xEF01);
    assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x1020_EF01);
    assert_eq!(memory_access.halfword_writes(), &[(0x8000_3202, 0xEF01)]);
}

#[test]
fn executes_store_and_load_word_update_sequences_while_mutating_the_base_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8171_2345;
            general_purpose_registers[6] = 0x8000_31FC;
            general_purpose_registers[8] = 0x8000_31FC;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_store_word_update_instruction(4, 6, 4)),
        (0x8000_3104, encode_load_word_and_zero_update_instruction(7, 8, 4)),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(6).unwrap(), 0x8000_3200);
    assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x8171_2345);
    assert_eq!(execution_state.general_purpose_register(8).unwrap(), 0x8000_3200);
    assert_eq!(execution_state.program_counter(), 0x8000_3108);
    assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x8171_2345);
    assert_eq!(memory_access.writes(), &[(0x8000_3200, 0x8171_2345)]);
}

#[test]
fn executes_update_form_byte_and_halfword_sequences_while_mutating_the_base_registers() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x1234_A5EF;
            general_purpose_registers[6] = 0x8000_31FC;
            general_purpose_registers[8] = 0x8000_31FE;
            general_purpose_registers[10] = 0x8000_3201;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
        (0x8000_3100, encode_store_byte_update_instruction(4, 6, 5)),
        (0x8000_3104, encode_load_byte_and_zero_update_instruction(7, 10, 0)),
        (0x8000_3108, encode_store_halfword_update_instruction(4, 8, 4)),
        (0x8000_310C, encode_load_halfword_and_zero_update_instruction(9, 6, 1)),
        (0x8000_3200, 0x1020_3040),
        (0x8000_3204, 0x5060_7080),
    ]);

    let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(4), &mut memory_access).unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(6).unwrap(), 0x8000_3202);
    assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x0000_00EF);
    assert_eq!(execution_state.general_purpose_register(8).unwrap(), 0x8000_3202);
    assert_eq!(execution_state.general_purpose_register(9).unwrap(), 0x0000_A5EF);
    assert_eq!(execution_state.general_purpose_register(10).unwrap(), 0x8000_3201);
    assert_eq!(execution_state.program_counter(), 0x8000_3110);
    assert_eq!(memory_access.read_byte(0x8000_3201).unwrap(), 0xEF);
    assert_eq!(memory_access.read_halfword(0x8000_3202).unwrap(), 0xA5EF);
    assert_eq!(memory_access.byte_writes(), &[(0x8000_3201, 0xEF)]);
    assert_eq!(memory_access.halfword_writes(), &[(0x8000_3202, 0xA5EF)]);
}

#[test]
fn rejects_update_form_word_accesses_that_use_r0_as_the_base_register() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_store_word_update_instruction(4, 0, 4))]);

    let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

    assert_eq!(
        execution_error.message(),
        "broadway interpreter cannot execute update-form load/store opcode 0x94800004 at 0x80003100 because r0 cannot be used as the update base register"
    );
}

#[test]
fn rejects_lwzu_when_the_target_and_base_registers_match() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[7] = 0x8000_31FC;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_load_word_and_zero_update_instruction(7, 7, 4))]);

    let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

    assert_eq!(
        execution_error.message(),
        "broadway interpreter cannot execute lwzu opcode 0x84E70004 at 0x80003100 because the target register r7 matches the update base register"
    );
}

#[test]
fn rejects_lbzu_when_the_target_and_base_registers_match() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[7] = 0x8000_31FC;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_load_byte_and_zero_update_instruction(7, 7, 4))]);

    let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

    assert_eq!(
        execution_error.message(),
        "broadway interpreter cannot execute lbzu opcode 0x8CE70004 at 0x80003100 because the target register r7 matches the update base register"
    );
}

#[test]
fn rejects_lhzu_when_the_target_and_base_registers_match() {
    let mut execution_state = BroadwayExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[7] = 0x8000_31FC;
            general_purpose_registers
        },
        0,
        0x8000_3100,
    );
    let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_load_halfword_and_zero_update_instruction(7, 7, 4))]);

    let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

    assert_eq!(
        execution_error.message(),
        "broadway interpreter cannot execute lhzu opcode 0xA4E70004 at 0x80003100 because the target register r7 matches the update base register"
    );
}

fn encode_branch_immediate_instruction(
    branch_target_offset: i32,
    absolute_addressing: bool,
    link: bool,
) -> u32 {
    assert_eq!(branch_target_offset & 0x3, 0);

    (POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE << 26) | ((branch_target_offset as u32) & 0x03FF_FFFC) | (u32::from(absolute_addressing) << 1) | u32::from(link)
}

fn encode_branch_conditional_instruction(
    branch_options: u32,
    branch_condition_bit_index: u32,
    branch_target_offset: i16,
    absolute_addressing: bool,
    link: bool,
) -> u32 {
    assert_eq!(branch_target_offset & 0x3, 0);

    (POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_IMMEDIATE << 26)
        | (branch_options << 21)
        | (branch_condition_bit_index << 16)
        | (u32::from(branch_target_offset as u16) & 0xFFFC)
        | (u32::from(absolute_addressing) << 1)
        | u32::from(link)
}

fn encode_compare_immediate_instruction(
    condition_register_field_index: u32,
    register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_COMPARE_IMMEDIATE << 26) | (condition_register_field_index << 23) | (register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_compare_instruction(
    condition_register_field_index: u32,
    left_register_index: u32,
    right_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
        | (condition_register_field_index << 23)
        | (left_register_index << 16)
        | (right_register_index << 11)
        | (POWERPC_COMPARE_SECONDARY_OPCODE << 1)
}

fn encode_compare_logical_instruction(
    condition_register_field_index: u32,
    left_register_index: u32,
    right_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
        | (condition_register_field_index << 23)
        | (left_register_index << 16)
        | (right_register_index << 11)
        | (POWERPC_COMPARE_LOGICAL_SECONDARY_OPCODE << 1)
}

fn encode_add_immediate_instruction(
    destination_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_ADDI << 26) | (destination_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_addis_instruction(
    destination_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_ADDIS << 26) | (destination_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_or_immediate_instruction(
    source_register_index: u32,
    destination_register_index: u32,
    immediate_value: u16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_ORI << 26) | (source_register_index << 21) | (destination_register_index << 16) | u32::from(immediate_value)
}

fn encode_or_immediate_shifted_instruction(
    source_register_index: u32,
    destination_register_index: u32,
    immediate_value: u16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_ORIS << 26) | (source_register_index << 21) | (destination_register_index << 16) | u32::from(immediate_value)
}

fn encode_move_from_special_purpose_register_instruction(
    target_register_index: u32,
    special_purpose_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
        | (target_register_index << 21)
        | encode_special_purpose_register_field(special_purpose_register_index)
        | (POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE << 1)
}

fn encode_move_from_segment_register_instruction(
    target_register_index: u32,
    segment_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (target_register_index << 21) | ((segment_register_index & 0xF) << 16) | (595 << 1)
}

fn encode_move_from_indexed_segment_register_instruction(
    target_register_index: u32,
    index_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (target_register_index << 21) | (index_register_index << 11) | (659 << 1)
}

fn encode_move_from_condition_register_instruction(target_register_index: u32) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (target_register_index << 21) | (POWERPC_MOVE_FROM_CONDITION_REGISTER_SECONDARY_OPCODE << 1)
}

fn encode_move_from_machine_state_register_instruction(target_register_index: u32) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (target_register_index << 21) | (83 << 1)
}

fn encode_move_to_condition_register_fields_instruction(
    source_register_index: u32,
    condition_register_field_mask: u8,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
        | (source_register_index << 21)
        | (u32::from(condition_register_field_mask) << 12)
        | (POWERPC_MOVE_TO_CONDITION_REGISTER_FIELDS_SECONDARY_OPCODE << 1)
}

fn encode_move_condition_register_from_fixed_point_exception_register_instruction(destination_field_index: u32) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
        | (destination_field_index << 23)
        | (POWERPC_MOVE_TO_CONDITION_REGISTER_FROM_FIXED_POINT_EXCEPTION_REGISTER_SECONDARY_OPCODE << 1)
}

fn encode_move_condition_register_field_instruction(
    destination_field_index: u32,
    source_field_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER << 26)
        | (destination_field_index << 23)
        | (source_field_index << 18)
        | (POWERPC_MOVE_CONDITION_REGISTER_FIELD_SECONDARY_OPCODE << 1)
}

fn encode_condition_register_logical_instruction(
    destination_bit_index: u32,
    left_source_bit_index: u32,
    right_source_bit_index: u32,
    secondary_opcode: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER << 26)
        | (destination_bit_index << 21)
        | (left_source_bit_index << 16)
        | (right_source_bit_index << 11)
        | (secondary_opcode << 1)
}

fn encode_isync_instruction() -> u32 {
    (POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER << 26) | (POWERPC_ISYNC_SECONDARY_OPCODE << 1)
}

fn encode_return_from_interrupt_instruction() -> u32 {
    (POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER << 26) | (POWERPC_RETURN_FROM_INTERRUPT_SECONDARY_OPCODE << 1)
}

fn encode_system_call_instruction() -> u32 {
    POWERPC_PRIMARY_OPCODE_SYSTEM_CALL << 26
}

fn encode_move_to_special_purpose_register_instruction(
    source_register_index: u32,
    special_purpose_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
        | (source_register_index << 21)
        | encode_special_purpose_register_field(special_purpose_register_index)
        | (POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE << 1)
}

fn encode_move_to_segment_register_instruction(
    source_register_index: u32,
    segment_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (source_register_index << 21) | ((segment_register_index & 0xF) << 16) | (210 << 1)
}

fn encode_move_to_indexed_segment_register_instruction(
    source_register_index: u32,
    index_register_index: u32,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (source_register_index << 21) | (index_register_index << 11) | (242 << 1)
}

fn encode_move_to_machine_state_register_instruction(source_register_index: u32) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (source_register_index << 21) | (146 << 1)
}

fn encode_sync_instruction() -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (POWERPC_SYNC_SECONDARY_OPCODE << 1)
}

fn encode_eieio_instruction() -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26) | (POWERPC_EIEIO_SECONDARY_OPCODE << 1)
}

fn encode_logical_or_instruction(
    source_register_index: u32,
    destination_register_index: u32,
    secondary_source_register_index: u32,
    record: bool,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
        | (source_register_index << 21)
        | (destination_register_index << 16)
        | (secondary_source_register_index << 11)
        | (POWERPC_OR_SECONDARY_OPCODE << 1)
        | u32::from(record)
}

fn encode_load_word_and_zero_instruction(
    target_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_LWZ << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_load_byte_and_zero_instruction(
    target_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_LBZ << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_load_byte_and_zero_update_instruction(
    target_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_LBZU << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_load_halfword_and_zero_instruction(
    target_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_LHZ << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_load_halfword_and_zero_update_instruction(
    target_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_LHZU << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_load_word_and_zero_update_instruction(
    target_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_LWZU << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_store_word_instruction(
    source_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_STW << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_store_byte_instruction(
    source_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_STB << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_store_byte_update_instruction(
    source_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_STBU << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_store_halfword_instruction(
    source_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_STH << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_store_halfword_update_instruction(
    source_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_STHU << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_store_word_update_instruction(
    source_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (POWERPC_PRIMARY_OPCODE_STWU << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_special_purpose_register_field(special_purpose_register_index: u32) -> u32 {
    ((special_purpose_register_index & 0x1F) << 16) | (((special_purpose_register_index >> 5) & 0x1F) << 11)
}

#[derive(Default)]
struct TestBroadwayMemoryAccess {
    bytes_by_address: RefCell<BTreeMap<u32, u8>>,
    writes: Vec<(u32, u32)>,
    byte_writes: Vec<(u32, u8)>,
    halfword_writes: Vec<(u32, u16)>,
}

impl TestBroadwayMemoryAccess {
    fn with_word_entries<const ENTRY_COUNT: usize>(entries: [(u32, u32); ENTRY_COUNT]) -> Self {
        let memory_access = Self::default();
        {
            let mut bytes_by_address = memory_access.bytes_by_address.borrow_mut();
            for (address, value) in entries {
                insert_big_endian_bytes(&mut bytes_by_address, address, &value.to_be_bytes());
            }
        }

        memory_access
    }

    fn read_word(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let read_bytes = read_big_endian_bytes::<4>(&self.bytes_by_address.borrow(), address)?;
        Ok(u32::from_be_bytes(read_bytes))
    }

    fn read_halfword(
        &self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        let read_bytes = read_big_endian_bytes::<2>(&self.bytes_by_address.borrow(), address)?;
        Ok(u16::from_be_bytes(read_bytes))
    }

    fn read_byte(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.bytes_by_address
            .borrow()
            .get(&address)
            .copied()
            .ok_or_else(|| DolrusError::new(format!("unexpected broadway memory read at 0x{address:08X}")))
    }

    fn writes(&self) -> &[(u32, u32)] {
        &self.writes
    }

    fn byte_writes(&self) -> &[(u32, u8)] {
        &self.byte_writes
    }

    fn halfword_writes(&self) -> &[(u32, u16)] {
        &self.halfword_writes
    }
}

impl BroadwayMemoryAccess for TestBroadwayMemoryAccess {
    fn read_u8(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.read_byte(address)
    }

    fn read_u16(
        &mut self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        self.read_halfword(address)
    }

    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_word(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.bytes_by_address.borrow_mut().insert(address, value);
        self.byte_writes.push((address, value));
        Ok(())
    }

    fn write_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        insert_big_endian_bytes(&mut self.bytes_by_address.borrow_mut(), address, &value.to_be_bytes());
        self.halfword_writes.push((address, value));
        Ok(())
    }

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        insert_big_endian_bytes(&mut self.bytes_by_address.borrow_mut(), address, &value.to_be_bytes());
        self.writes.push((address, value));
        Ok(())
    }
}

fn insert_big_endian_bytes(
    bytes_by_address: &mut BTreeMap<u32, u8>,
    address: u32,
    bytes: &[u8],
) {
    for (byte_offset, byte_value) in bytes.iter().enumerate() {
        bytes_by_address.insert(address + (byte_offset as u32), *byte_value);
    }
}

fn read_big_endian_bytes<const BYTE_COUNT: usize>(
    bytes_by_address: &BTreeMap<u32, u8>,
    address: u32,
) -> Result<[u8; BYTE_COUNT], DolrusError> {
    let mut read_bytes = [0; BYTE_COUNT];
    for (byte_offset, destination_byte) in read_bytes.iter_mut().enumerate() {
        *destination_byte = bytes_by_address
            .get(&(address + (byte_offset as u32)))
            .copied()
            .ok_or_else(|| DolrusError::new(format!("unexpected broadway memory read at 0x{address:08X}")))?;
    }

    Ok(read_bytes)
}
