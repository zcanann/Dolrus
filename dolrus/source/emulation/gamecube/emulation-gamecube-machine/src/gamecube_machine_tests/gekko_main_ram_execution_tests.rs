use emulation_powerpc_core::{MachineStateRegister, PowerPcFixedPointExceptionRegister, PowerPcPrivilegeLevel};
use emulation_powerpc_gekko::GekkoExecutionState;
use emulation_powerpc_interpreter::{
    InterpreterStopReason, POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_DATA_STORAGE_VECTOR_ADDRESS,
    POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_DECREMENTER_VECTOR_ADDRESS, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS, POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_PROGRAM_VECTOR_ADDRESS,
    POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX,
    POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX, PowerPcInterpreterRunOutcome,
};

use crate::{GameCubeMachine, GameCubeMachineApploaderMainLoopDisposition, GameCubeMachineApploaderTransferRequest};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_gamecube_load_report, standard_apploader_function_table,
    transition_machine_to_main_dol_ready,
};

#[test]
fn executes_mem1_seeded_report_stub_instructions_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let report_stub_address = machine.apploader_bootstrap_surface().report_stub_address();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0x8123_4567,
        report_stub_address,
    );

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.program_counter(), 0x8123_4564);
    assert_eq!(execution_state.link_register(), 0x8123_4567);
}

#[test]
fn executes_the_staged_apploader_entry_stub_and_populates_the_callback_table() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let executed_instruction_count = machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert!(executed_instruction_count > 0);
    assert_eq!(
        machine
            .read_apploader_bootstrap_state()
            .unwrap()
            .entry_function_table(),
        standard_apploader_function_table()
    );
    assert_eq!(machine.gekko_boot_state().program_counter(), 0);

    machine.begin_apploader_init_call().unwrap();

    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0040);
}

#[test]
fn executes_the_staged_apploader_init_stub_before_transitioning_to_main() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();

    let executed_instruction_count = machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert!(executed_instruction_count > 0);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0);
    machine.begin_apploader_main_call().unwrap();
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0060);
}

#[test]
fn executes_the_staged_apploader_main_stub_and_completes_a_real_transfer_step() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();

    let executed_instruction_count = machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert!(executed_instruction_count > 0);
    let transfer_request = machine
        .read_apploader_bootstrap_state()
        .unwrap()
        .transfer_request();
    assert_eq!(transfer_request, GameCubeMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00));

    let loop_disposition = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(loop_disposition, GameCubeMachineApploaderMainLoopDisposition::Continue);
    assert_eq!(
        machine
            .read_apploader_bootstrap_state()
            .unwrap()
            .entry_function_table(),
        crate::GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0098, 0x8120_00A0)
    );
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0098);
    assert_eq!(
        machine
            .read_main_ram_bytes(transfer_request.target_address(), usize::try_from(transfer_request.byte_count()).unwrap(),)
            .unwrap(),
        &load_report
            .optical_disc_image()
            .read_bytes(
                u64::from(transfer_request.disc_offset_word_units()) * 4,
                u64::from(transfer_request.byte_count()),
            )
            .unwrap()[..]
    );
    assert_eq!(
        machine
            .read_main_ram_u32(
                machine
                    .apploader_bootstrap_surface()
                    .init_function_pointer_address()
            )
            .unwrap(),
        0x0000_0100
    );
}

#[test]
fn executes_the_staged_apploader_close_stub_and_advances_to_the_main_dol_entry_point() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    let first_loop_disposition = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(first_loop_disposition, GameCubeMachineApploaderMainLoopDisposition::Continue);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0098);

    let second_main_executed_instruction_count = machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert!(second_main_executed_instruction_count > 0);
    let second_loop_disposition = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(second_loop_disposition, GameCubeMachineApploaderMainLoopDisposition::AdvanceToClose);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_00A0);

    let close_executed_instruction_count = machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert!(close_executed_instruction_count > 0);
    let close_call_result = machine.complete_apploader_close_call().unwrap();

    assert_eq!(close_call_result, 0x8000_3100);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8000_3100);
}

#[test]
fn executes_the_staged_main_dol_entry_stub_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_link_register(0x8123_4567);
    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 18)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(18, InterpreterStopReason::BudgetExhausted));
    assert_eq!(
        machine
            .read_main_ram_bytes(main_dol_image.sections()[0].load_address(), main_dol_image.sections()[0].byte_count())
            .unwrap(),
        main_dol_image.sections()[0].bytes()
    );
    assert_eq!(
        machine
            .read_main_ram_u32(main_dol_image.sections()[0].load_address())
            .unwrap(),
        0x7D88_02A6
    );
    assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8170_0002);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8171_2345);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.general_purpose_register(6).unwrap(), 0x8000_3204);
    assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x8171_2345);
    assert_eq!(execution_state.general_purpose_register(8).unwrap(), 0x8000_3200);
    assert_eq!(execution_state.general_purpose_register(9).unwrap(), 0x0000_0024);
    assert_eq!(execution_state.general_purpose_register(10).unwrap(), 0x0000_2424);
    assert_eq!(execution_state.general_purpose_register(11).unwrap(), 0x8000_3205);
    assert_eq!(execution_state.link_register(), 0x8123_4567);
    assert_eq!(
        machine
            .read_main_ram_bytes(main_dol_image.sections()[1].load_address(), main_dol_image.sections()[1].byte_count())
            .unwrap(),
        &[0x81, 0x71, 0x23, 0x45, 0x24, 0x24]
    );
    assert_eq!(machine.read_main_ram_u8(0x8000_3205).unwrap(), 0x24);
    assert_eq!(machine.read_main_ram_u16(0x8170_0002).unwrap(), 0x2424);
    assert_eq!(execution_state.program_counter(), 0x8123_4564);
}

#[test]
fn executes_conditional_compare_and_branch_sequences_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 1;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(0x8000_3400, encode_compare_immediate_instruction(0, 3, 0))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_branch_conditional_instruction(4, 2, 0xC, false, false))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3408, encode_add_immediate_instruction(4, 0, 0x1111))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3410, encode_add_immediate_instruction(4, 0, 0x2222))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 3)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x4000_0000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x2222);
    assert_eq!(execution_state.program_counter(), 0x8000_3414);
}

#[test]
fn executes_signed_and_logical_register_compare_sequences_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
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
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(0x8000_3400, encode_compare_instruction(0, 4, 5))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_compare_logical_instruction(1, 6, 7))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x8400_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3408);
}

#[test]
fn executes_move_from_condition_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 1;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(0x8000_3400, encode_compare_immediate_instruction(0, 3, 0))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_move_from_condition_register_instruction(9))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x4000_0000);
    assert_eq!(execution_state.general_purpose_register(9).unwrap(), 0x4000_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3408);
}

#[test]
fn executes_move_to_condition_register_fields_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[6] = 0x1234_5678;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_condition_register(0xA0B0_C0D0);

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_to_condition_register_fields_instruction(6, 0xA4))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x1030_C6D0);
    assert_eq!(execution_state.general_purpose_register(6).unwrap(), 0x1234_5678);
    assert_eq!(execution_state.program_counter(), 0x8000_3404);
}

#[test]
fn executes_move_condition_register_field_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_condition_register(0x1234_5678);

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_condition_register_field_instruction(5, 1))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x1234_5278);
    assert_eq!(execution_state.program_counter(), 0x8000_3404);
}

#[test]
fn executes_condition_register_logical_instructions_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_condition_register(0x00A5_0000);

    machine
        .write_main_ram_u32(0x8000_3400, encode_condition_register_logical_instruction(0, 8, 9, 257))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_condition_register_logical_instruction(1, 8, 9, 129))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3408, encode_condition_register_logical_instruction(2, 9, 11, 289))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_340C, encode_condition_register_logical_instruction(3, 10, 13, 225))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3410, encode_condition_register_logical_instruction(4, 11, 12, 33))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3414, encode_condition_register_logical_instruction(5, 9, 13, 449))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3418, encode_condition_register_logical_instruction(6, 13, 14, 417))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_341C, encode_condition_register_logical_instruction(7, 8, 10, 193))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 8)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(8, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x6EA5_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3420);
}

#[test]
fn executes_machine_state_register_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_0030;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_from_machine_state_register_instruction(12))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_move_to_machine_state_register_instruction(4))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3408, encode_move_from_machine_state_register_instruction(13))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 3)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0010);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0030);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_340C);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_machine_state_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false), [0; 32], 0, 0x8000_3400);

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_from_machine_state_register_instruction(12))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4020);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn executes_return_from_interrupt_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_srr0(0x8123_4567);
    execution_state.set_srr1(0xFFFF_4030);

    machine
        .write_main_ram_u32(0x8000_3400, encode_return_from_interrupt_instruction())
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8123_4564,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8123_4568,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
    );
    assert_eq!(execution_state.program_counter(), 0x8123_4564);
}

#[test]
fn executes_system_call_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
        [0; 32],
        0x8123_4567,
        0x8000_3400,
    );
    execution_state.set_srr0(0xDEAD_BEEF);
    execution_state.set_srr1(0xCAFE_BABE);

    machine
        .write_main_ram_u32(0x8000_3400, encode_system_call_instruction())
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_0C00,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_0C04,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_0C08, encode_move_from_machine_state_register_instruction(14))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 4)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3404);
    assert_eq!(execution_state.srr1(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8000_3404);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x4030);
    assert_eq!(execution_state.general_purpose_register(14).unwrap(), 0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_0C0C);
}

#[test]
fn executes_fixed_point_exception_register_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xE000_0042;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_fixed_point_exception_register(PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_from_special_purpose_register_instruction(12, 1))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_move_to_special_purpose_register_instruction(4, 1))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3408, encode_move_from_special_purpose_register_instruction(13, 1))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 3)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0xA000_0012);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0xE000_0042);
    assert_eq!(
        execution_state.fixed_point_exception_register(),
        PowerPcFixedPointExceptionRegister::new(true, true, true, 0x42)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_340C);
}

#[test]
fn executes_decrementer_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0016;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_decrementer(0x8123_4567);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3404,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.decrementer(), 0x9000_0015);
    assert_eq!(execution_state.program_counter(), 0x8000_3408);
}

#[test]
fn executes_processor_version_register_reads_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0008_3214);
    assert_eq!(execution_state.program_counter(), 0x8000_3404);
}

#[test]
fn executes_sdr1_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x5678_0000;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_sdr1(0x1234_0000);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3404,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x1234_0000);
    assert_eq!(execution_state.sdr1(), 0x5678_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3408);
}

#[test]
fn executes_segment_register_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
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
        0x8000_3400,
    );
    execution_state.set_segment_register(5, 0x8123_4567).unwrap();
    execution_state.set_segment_register(10, 0x1234_000A).unwrap();

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_from_segment_register_instruction(12, 5))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_move_to_segment_register_instruction(4, 15))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3408, encode_move_from_indexed_segment_register_instruction(13, 8))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_340C, encode_move_to_indexed_segment_register_instruction(10, 9))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 4)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4567);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x1234_000A);
    assert_eq!(execution_state.segment_register(2).unwrap(), 0x9000_0002);
    assert_eq!(execution_state.segment_register(15).unwrap(), 0xF000_000F);
    assert_eq!(execution_state.program_counter(), 0x8000_3410);
}

#[test]
fn executes_hid_register_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_FFFF;
            general_purpose_registers[5] = 0x1234_5678;
            general_purpose_registers[6] = 0xABCD_0000;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_hid2_register(0xEA55_0000);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3404,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3408,
            encode_move_from_special_purpose_register_instruction(14, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_340C,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3410,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3414,
            encode_move_to_special_purpose_register_instruction(6, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 6)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(6, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0011_C464);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x8000_0000);
    assert_eq!(execution_state.general_purpose_register(14).unwrap(), 0xEA55_0000);
    assert_eq!(execution_state.hid0_register(), 0xFFFF_F7FF);
    assert_eq!(execution_state.hid1_register(), 0x1000_0000);
    assert_eq!(execution_state.hid2_register(), 0xAACD_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3418);
}

#[test]
fn clears_a_latched_decrementer_exception_when_mtdec_rewrites_a_nonnegative_value_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x0000_0010;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_decrementer(0xFFFF_FFFC);
    execution_state.set_pending_decrementer_exception(true);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.decrementer(), 0x0000_000F);
    assert!(!execution_state.pending_decrementer_exception());
    assert_eq!(execution_state.program_counter(), 0x8000_3404);
}

#[test]
fn executes_srr_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8000_31A8;
            general_purpose_registers[5] = 0x0000_4030;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3404,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3408,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_340C,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 4)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_31A8);
    assert_eq!(execution_state.srr1(), 0x0000_4030);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8000_31A8);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0000_4030);
    assert_eq!(execution_state.program_counter(), 0x8000_3410);
}

#[test]
fn executes_sprg_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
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
        0x8000_3400,
    );
    execution_state.set_sprg_register(0, 0x8123_4560).unwrap();
    execution_state.set_sprg_register(1, 0x8123_4564).unwrap();
    execution_state.set_sprg_register(2, 0x8123_4568).unwrap();
    execution_state.set_sprg_register(3, 0x8123_456C).unwrap();

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3404,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3408,
            encode_move_to_special_purpose_register_instruction(6, POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_340C,
            encode_move_to_special_purpose_register_instruction(7, POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 4)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4560);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x8123_4564);
    assert_eq!(execution_state.sprg_register(2).unwrap(), 0x9000_0003);
    assert_eq!(execution_state.sprg_register(3).unwrap(), 0x9000_0004);
    assert_eq!(execution_state.program_counter(), 0x8000_3410);
}

#[test]
fn executes_block_address_translation_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_1FFE;
            general_purpose_registers[5] = 0x0000_0002;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_bat_register(0, 0x8123_1FFE).unwrap();
    execution_state.set_bat_register(15, 0x0123_0002).unwrap();

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3404,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3408,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_340C,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 4)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_1FFE);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0123_0002);
    assert_eq!(execution_state.bat_register(0).unwrap(), 0x9000_1FFE);
    assert_eq!(execution_state.bat_register(15).unwrap(), 0x0000_0002);
    assert_eq!(execution_state.program_counter(), 0x8000_3410);
}

#[test]
fn executes_time_base_moves_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0001;
            general_purpose_registers[5] = 0x0000_0002;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3404,
            encode_move_from_special_purpose_register_instruction(13, POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_3408,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            0x8000_340C,
            encode_move_to_special_purpose_register_instruction(5, POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 4)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x0123_4567);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x89AB_CDF0);
    assert_eq!(execution_state.time_base(), 0x9000_0001_0000_0003);
    assert_eq!(execution_state.program_counter(), 0x8000_3410);
}

#[test]
fn advances_time_base_and_decrementer_after_each_gamecube_main_ram_instruction() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_decrementer(5);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);

    machine
        .write_main_ram_u32(0x8000_3400, encode_add_immediate_instruction(4, 0, 1))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_add_immediate_instruction(5, 4, 2))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3408, encode_add_immediate_instruction(6, 5, 3))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 3)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(3, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 1);
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 3);
    assert_eq!(execution_state.general_purpose_register(6).unwrap(), 6);
    assert_eq!(execution_state.decrementer(), 2);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDF2);
    assert_eq!(execution_state.program_counter(), 0x8000_340C);
}

#[test]
fn takes_decrementer_exception_after_decrementer_underflow_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new_with_external_interrupt_enabled(PowerPcPrivilegeLevel::User, true, true, true),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_decrementer(0);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);

    machine
        .write_main_ram_u32(0x8000_3400, encode_add_immediate_instruction(4, 0, 1))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 1);
    assert_eq!(execution_state.decrementer(), u32::MAX);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDF0);
    assert_eq!(execution_state.srr0(), 0x8000_3404);
    assert_eq!(execution_state.srr1(), 0xC030);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_DECREMENTER_VECTOR_ADDRESS);
}

#[test]
fn takes_a_latched_decrementer_exception_after_mtmsr_enables_external_interrupts_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[5] = 0x8030;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_decrementer(0);

    machine
        .write_main_ram_u32(0x8000_3400, encode_add_immediate_instruction(4, 0, 1))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_move_to_machine_state_register_instruction(5))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 1);
    assert_eq!(execution_state.decrementer(), 0xFFFF_FFFE);
    assert_eq!(execution_state.srr0(), 0x8000_3408);
    assert_eq!(execution_state.srr1(), 0x8030);
    assert!(!execution_state.pending_decrementer_exception());
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_DECREMENTER_VECTOR_ADDRESS);
}

#[test]
fn takes_a_latched_decrementer_exception_after_return_from_interrupt_restores_external_interrupts_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_decrementer(0x8000_0010);
    execution_state.set_pending_decrementer_exception(true);
    execution_state.set_srr0(0x8123_4567);
    execution_state.set_srr1(0xFFFF_C030);
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);

    machine
        .write_main_ram_u32(0x8000_3400, encode_return_from_interrupt_instruction())
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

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
fn takes_program_exception_for_user_mode_move_from_sprg_special_purpose_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false), [0; 32], 0, 0x8000_3400);
    execution_state.set_sprg_register(0, 0x8123_4560).unwrap();

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4020);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(execution_state.sprg_register(0).unwrap(), 0x8123_4560);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_instruction_bat_special_purpose_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x8123_4567;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_bat_register(0, 0xCAFE_BABE).unwrap();

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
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
fn takes_program_exception_for_user_mode_move_to_time_base_special_purpose_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0001;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_time_base(0x0123_4567_89AB_CDEF);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x9000_0001);
    assert_eq!(execution_state.time_base(), 0x0123_4567_89AB_CDF0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_sdr1_special_purpose_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false), [0; 32], 0, 0x8000_3400);
    execution_state.set_sdr1(0x1234_0000);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(execution_state.sdr1(), 0x1234_0000);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_indexed_segment_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[8] = 0x3000_0000;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_segment_register(3, 0x8123_4567).unwrap();

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_from_indexed_segment_register_instruction(12, 8))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(execution_state.segment_register(3).unwrap(), 0x8123_4567);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_from_processor_version_special_purpose_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false), [0; 32], 0, 0x8000_3400);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_from_special_purpose_register_instruction(12, POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_hid0_special_purpose_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0xFFFF_FFFF;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0xFFFF_FFFF);
    assert_eq!(execution_state.hid0_register(), 0x0011_C464);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn takes_program_exception_for_user_mode_move_to_decrementer_special_purpose_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, false, false),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[4] = 0x9000_0016;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_decrementer(0xCAFE_BABE);

    machine
        .write_main_ram_u32(
            0x8000_3400,
            encode_move_to_special_purpose_register_instruction(4, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX),
        )
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x4000);
    assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x9000_0016);
    assert_eq!(execution_state.decrementer(), 0xCAFE_BABD);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.program_counter(), POWERPC_PROGRAM_VECTOR_ADDRESS);
}

#[test]
fn executes_move_to_condition_register_from_fixed_point_exception_register_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_condition_register(0x1234_5678);
    execution_state.set_fixed_point_exception_register(PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));

    machine
        .write_main_ram_u32(0x8000_3400, encode_move_condition_register_from_fixed_point_exception_register_instruction(5))
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_move_from_special_purpose_register_instruction(13, 1))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0x1234_5A78);
    assert_eq!(execution_state.general_purpose_register(13).unwrap(), 0x0000_0012);
    assert_eq!(
        execution_state.fixed_point_exception_register(),
        PowerPcFixedPointExceptionRegister::new(false, false, false, 0x12)
    );
    assert_eq!(execution_state.program_counter(), 0x8000_3408);
}

#[test]
fn executes_synchronization_barriers_through_the_gamecube_machine_fetch_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8000_3400,
    );
    execution_state.set_condition_register(0xA5A5_0000);
    execution_state.set_count_register(0x9000_0001);

    machine
        .write_main_ram_u32(0x8000_3400, encode_isync_instruction())
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3404, encode_sync_instruction())
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_3408, encode_eieio_instruction())
        .unwrap();
    machine
        .write_main_ram_u32(0x8000_340C, encode_add_immediate_instruction(5, 0, 0x1234))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 4)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.condition_register(), 0xA5A5_0000);
    assert_eq!(execution_state.count_register(), 0x9000_0001);
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0x1234);
    assert_eq!(execution_state.program_counter(), 0x8000_3410);
}

#[test]
fn captures_the_first_main_dol_mem1_reads_when_requested() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    let execution_capture = machine
        .execute_gekko_instructions_from_main_ram_with_capture(&mut execution_state, 18, 3, 0, None)
        .unwrap();

    assert_eq!(
        execution_capture.run_outcome(),
        PowerPcInterpreterRunOutcome::new(18, InterpreterStopReason::BudgetExhausted)
    );
    assert_eq!(
        execution_capture.main_ram_read_captures(),
        &[
            emulation_powerpc_interpreter::PowerPcMainRamReadCapture::new(10, 0x8000_3200, 4, 0x8171_2345),
            emulation_powerpc_interpreter::PowerPcMainRamReadCapture::new(12, 0x8000_3204, 1, 0x24),
            emulation_powerpc_interpreter::PowerPcMainRamReadCapture::new(14, 0x8000_3204, 2, 0x2424),
        ]
    );
    assert_eq!(execution_capture.main_ram_write_captures().len(), 0);
}

#[test]
fn captures_the_first_main_dol_mem1_write_when_requested() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    let execution_capture = machine
        .execute_gekko_instructions_from_main_ram_with_capture(&mut execution_state, 18, 0, 1, None)
        .unwrap();

    assert_eq!(
        execution_capture.run_outcome(),
        PowerPcInterpreterRunOutcome::new(18, InterpreterStopReason::BudgetExhausted)
    );
    assert_eq!(execution_capture.main_ram_write_captures().len(), 1);
    assert_eq!(
        execution_capture.main_ram_write_captures()[0],
        emulation_powerpc_interpreter::PowerPcMainRamWriteCapture::new(8, 0x8000_3200, 4, 0x8171_2345)
    );
    assert_eq!(machine.read_main_ram_u32(0x8000_3200).unwrap(), 0x8171_2345);
}

#[test]
fn translates_relocated_fetches_and_data_accesses_through_bats_on_the_gamecube_machine_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 0x9000_3200;
            general_purpose_registers[4] = 0x1122_3344;
            general_purpose_registers
        },
        0,
        0x9000_3400,
    );
    execution_state
        .set_bat_register(0, encode_bat_upper_register(0x9000_0000, 0, true, false))
        .unwrap();
    execution_state
        .set_bat_register(1, encode_bat_lower_register(0x0000_0000, 0b10))
        .unwrap();
    execution_state
        .set_bat_register(8, encode_bat_upper_register(0x9000_0000, 0, true, false))
        .unwrap();
    execution_state
        .set_bat_register(9, encode_bat_lower_register(0x0000_0000, 0b10))
        .unwrap();

    machine
        .write_main_ram_u32(0x0000_3400, encode_load_word_and_zero_instruction(5, 3, 0))
        .unwrap();
    machine
        .write_main_ram_u32(0x0000_3404, encode_store_word_instruction(4, 3, 4))
        .unwrap();
    machine.write_main_ram_u32(0x0000_3200, 0xA5EF_1234).unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0xA5EF_1234);
    assert_eq!(machine.read_main_ram_u32(0x0000_3204).unwrap(), 0x1122_3344);
    assert_eq!(execution_state.program_counter(), 0x9000_3408);
}

#[test]
fn translates_relocated_fetches_and_data_accesses_through_hashed_page_tables_on_the_gamecube_machine_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 0x9000_3200;
            general_purpose_registers[4] = 0x1122_3344;
            general_purpose_registers
        },
        0,
        0x9000_3400,
    );
    execution_state.set_sdr1(0x0001_0000);
    execution_state
        .set_segment_register(9, encode_page_translation_segment_register(false, false, false, 0x12345))
        .unwrap();

    machine
        .write_main_ram_u32(0x0000_3400, encode_load_word_and_zero_instruction(5, 3, 0))
        .unwrap();
    machine
        .write_main_ram_u32(0x0000_3404, encode_store_word_instruction(4, 3, 4))
        .unwrap();
    machine.write_main_ram_u32(0x0000_3200, 0xA5EF_1234).unwrap();
    seed_primary_page_table_entry_for_effective_address(
        &mut machine,
        execution_state.sdr1(),
        0x9000_3200,
        execution_state.segment_register(9).unwrap(),
        0x0000_3000,
        0b10,
    );

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();
    let page_table_entry_address = primary_page_table_entry_address(execution_state.sdr1(), 0x9000_3200, execution_state.segment_register(9).unwrap());

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0xA5EF_1234);
    assert_eq!(machine.read_main_ram_u32(0x0000_3204).unwrap(), 0x1122_3344);
    assert_eq!(
        machine.read_main_ram_u32(page_table_entry_address + 4).unwrap(),
        encode_page_table_entry_word_1(0x0000_3000, 0b10) | 0x0000_0180
    );
    assert_eq!(execution_state.program_counter(), 0x9000_3408);
}

#[test]
fn translates_relocated_fetches_and_data_accesses_through_secondary_hashed_page_tables_on_the_gamecube_machine_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 0xA000_3200;
            general_purpose_registers[4] = 0x5566_7788;
            general_purpose_registers
        },
        0,
        0xA000_3400,
    );
    execution_state.set_sdr1(0x0001_0000);
    execution_state
        .set_segment_register(10, encode_page_translation_segment_register(false, false, false, 0x00CAFE))
        .unwrap();

    machine
        .write_main_ram_u32(0x0000_5400, encode_load_word_and_zero_instruction(5, 3, 0))
        .unwrap();
    machine
        .write_main_ram_u32(0x0000_5404, encode_store_word_instruction(4, 3, 4))
        .unwrap();
    machine.write_main_ram_u32(0x0000_5200, 0x1234_5678).unwrap();
    seed_secondary_page_table_entry_for_effective_address(
        &mut machine,
        execution_state.sdr1(),
        0xA000_3200,
        execution_state.segment_register(10).unwrap(),
        0x0000_5000,
        0b10,
    );
    seed_secondary_page_table_entry_for_effective_address(
        &mut machine,
        execution_state.sdr1(),
        0xA000_3400,
        execution_state.segment_register(10).unwrap(),
        0x0000_5000,
        0b10,
    );

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 2)
        .unwrap();
    let data_page_table_entry_address = secondary_page_table_entry_address(execution_state.sdr1(), 0xA000_3200, execution_state.segment_register(10).unwrap());
    let instruction_page_table_entry_address =
        secondary_page_table_entry_address(execution_state.sdr1(), 0xA000_3400, execution_state.segment_register(10).unwrap());

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0x1234_5678);
    assert_eq!(machine.read_main_ram_u32(0x0000_5204).unwrap(), 0x5566_7788);
    assert_eq!(data_page_table_entry_address, instruction_page_table_entry_address);
    assert_eq!(
        machine
            .read_main_ram_u32(data_page_table_entry_address + 4)
            .unwrap(),
        encode_page_table_entry_word_1(0x0000_5000, 0b10) | 0x0000_0180
    );
    assert_eq!(execution_state.program_counter(), 0xA000_3408);
}

#[test]
fn takes_instruction_storage_protection_faults_for_no_execute_hashed_page_table_fetches_on_the_gamecube_machine_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
        [0; 32],
        0,
        0x9000_3400,
    );
    execution_state.set_sdr1(0x0001_0000);
    execution_state
        .set_segment_register(9, encode_page_translation_segment_register(false, false, true, 0x12345))
        .unwrap();

    machine
        .write_main_ram_u32(0x0000_3400, encode_add_immediate_instruction(5, 0, 0x1234))
        .unwrap();
    seed_primary_page_table_entry_for_effective_address(
        &mut machine,
        execution_state.sdr1(),
        0x9000_3400,
        execution_state.segment_register(9).unwrap(),
        0x0000_3000,
        0b10,
    );

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();
    let page_table_entry_address = primary_page_table_entry_address(execution_state.sdr1(), 0x9000_3400, execution_state.segment_register(9).unwrap());

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0);
    assert_eq!(execution_state.srr0(), 0x9000_3400);
    assert_eq!(
        execution_state.srr1(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false).to_powerpc_bits()
    );
    assert_eq!(execution_state.program_counter(), POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS);
    assert_eq!(
        machine.read_main_ram_u32(page_table_entry_address + 4).unwrap(),
        encode_page_table_entry_word_1(0x0000_3000, 0b10)
    );
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn takes_data_storage_protection_faults_for_write_protected_hashed_page_tables_on_the_gamecube_machine_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 0x9000_3200;
            general_purpose_registers[4] = 0x1122_3344;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state.set_sdr1(0x0001_0000);
    execution_state
        .set_segment_register(9, encode_page_translation_segment_register(true, false, false, 0x12345))
        .unwrap();

    machine
        .write_main_ram_u32(0x8000_3400, encode_store_word_instruction(4, 3, 0))
        .unwrap();
    seed_primary_page_table_entry_for_effective_address(
        &mut machine,
        execution_state.sdr1(),
        0x9000_3200,
        execution_state.segment_register(9).unwrap(),
        0x0000_3000,
        0b01,
    );

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();
    let page_table_entry_address = primary_page_table_entry_address(execution_state.sdr1(), 0x9000_3200, execution_state.segment_register(9).unwrap());

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(machine.read_main_ram_u32(0x0000_3200).unwrap(), 0);
    assert_eq!(execution_state.data_storage_interrupt_status_register(), 0x0200_0000);
    assert_eq!(execution_state.data_address_register(), 0x9000_3200);
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(
        execution_state.srr1(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true).to_powerpc_bits()
    );
    assert_eq!(execution_state.program_counter(), POWERPC_DATA_STORAGE_VECTOR_ADDRESS);
    assert_eq!(
        machine.read_main_ram_u32(page_table_entry_address + 4).unwrap(),
        encode_page_table_entry_word_1(0x0000_3000, 0b01)
    );
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn excludes_page_table_bit_updates_from_owner_visible_gamecube_capture_writes() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 0x9000_3200;
            general_purpose_registers[4] = 0x1122_3344;
            general_purpose_registers
        },
        0,
        0x9000_3400,
    );
    execution_state.set_sdr1(0x0001_0000);
    execution_state
        .set_segment_register(9, encode_page_translation_segment_register(false, false, false, 0x12345))
        .unwrap();

    machine
        .write_main_ram_u32(0x0000_3400, encode_load_word_and_zero_instruction(5, 3, 0))
        .unwrap();
    machine
        .write_main_ram_u32(0x0000_3404, encode_store_word_instruction(4, 3, 4))
        .unwrap();
    machine.write_main_ram_u32(0x0000_3200, 0xA5EF_1234).unwrap();
    seed_primary_page_table_entry_for_effective_address(
        &mut machine,
        execution_state.sdr1(),
        0x9000_3200,
        execution_state.segment_register(9).unwrap(),
        0x0000_3000,
        0b10,
    );

    let execution_capture = machine
        .execute_gekko_instructions_from_main_ram_with_capture(&mut execution_state, 2, 0, 1, None)
        .unwrap();

    assert_eq!(
        execution_capture.main_ram_write_captures(),
        &[emulation_powerpc_interpreter::PowerPcMainRamWriteCapture::new(
            1,
            0x0000_3204,
            4,
            0x1122_3344
        )]
    );
}

#[test]
fn takes_instruction_storage_page_faults_for_relocated_gekko_fetches_without_a_matching_bat() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
        [0; 32],
        0,
        0x9000_3400,
    );

    machine
        .write_main_ram_u32(0x0000_3400, encode_add_immediate_instruction(5, 0, 0x1234))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.srr0(), 0x9000_3400);
    assert_eq!(execution_state.srr1(), 0x4000_0020);
    assert_eq!(execution_state.program_counter(), POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn takes_data_storage_page_faults_for_relocated_gekko_loads_without_a_matching_bat() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 0x9000_3200;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );

    machine
        .write_main_ram_u32(0x8000_3400, encode_load_word_and_zero_instruction(5, 3, 0))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0);
    assert_eq!(execution_state.data_storage_interrupt_status_register(), 0x4000_0000);
    assert_eq!(execution_state.data_address_register(), 0x9000_3200);
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x0000_0010);
    assert_eq!(execution_state.program_counter(), POWERPC_DATA_STORAGE_VECTOR_ADDRESS);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn takes_data_storage_protection_faults_for_write_protected_gekko_bats() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
        {
            let mut general_purpose_registers = [0; 32];
            general_purpose_registers[3] = 0x9000_3200;
            general_purpose_registers[4] = 0x1122_3344;
            general_purpose_registers
        },
        0,
        0x8000_3400,
    );
    execution_state
        .set_bat_register(8, encode_bat_upper_register(0x9000_0000, 0, true, false))
        .unwrap();
    execution_state
        .set_bat_register(9, encode_bat_lower_register(0x0000_0000, 0b01))
        .unwrap();

    machine
        .write_main_ram_u32(0x8000_3400, encode_store_word_instruction(4, 3, 0))
        .unwrap();

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
    assert_eq!(machine.read_main_ram_u32(0x0000_3200).unwrap(), 0);
    assert_eq!(execution_state.data_storage_interrupt_status_register(), 0x0200_0000);
    assert_eq!(execution_state.data_address_register(), 0x9000_3200);
    assert_eq!(execution_state.srr0(), 0x8000_3400);
    assert_eq!(execution_state.srr1(), 0x0000_0010);
    assert_eq!(execution_state.program_counter(), POWERPC_DATA_STORAGE_VECTOR_ADDRESS);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn does_not_fetch_main_ram_when_the_requested_execution_budget_is_zero() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0x8123_4567,
        0xFFFF_FFFC,
    );

    let run_outcome = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 0)
        .unwrap();

    assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(0, InterpreterStopReason::BudgetExhausted));
    assert_eq!(execution_state.program_counter(), 0xFFFF_FFFC);
    assert_eq!(execution_state.link_register(), 0x8123_4567);
}

#[test]
fn surfaces_mem1_fetch_failures_with_the_current_program_counter() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let mut execution_state = GekkoExecutionState::new(
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
        [0; 32],
        0,
        0x8180_0000,
    );

    let execution_error = machine
        .execute_gekko_instructions_from_main_ram(&mut execution_state, 1)
        .unwrap_err();

    assert_eq!(
        execution_error.message(),
        "gamecube main RAM byte range 0x81800000..0x81800004 exceeds the MEM1 limit 0x81800000"
    );
    assert_eq!(execution_state.program_counter(), 0x8180_0000);
}

fn encode_add_immediate_instruction(
    destination_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (14 << 26) | (destination_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_load_word_and_zero_instruction(
    target_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (32 << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_store_word_instruction(
    source_register_index: u32,
    base_register_index: u32,
    immediate_value: i16,
) -> u32 {
    (36 << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_compare_immediate_instruction(
    condition_register_field_index: u32,
    register_index: u32,
    immediate_value: i16,
) -> u32 {
    (11 << 26) | (condition_register_field_index << 23) | (register_index << 16) | u32::from(immediate_value as u16)
}

fn encode_compare_instruction(
    condition_register_field_index: u32,
    left_register_index: u32,
    right_register_index: u32,
) -> u32 {
    (31 << 26) | (condition_register_field_index << 23) | (left_register_index << 16) | (right_register_index << 11)
}

fn encode_compare_logical_instruction(
    condition_register_field_index: u32,
    left_register_index: u32,
    right_register_index: u32,
) -> u32 {
    (31 << 26) | (condition_register_field_index << 23) | (left_register_index << 16) | (right_register_index << 11) | (32 << 1)
}

fn encode_move_from_condition_register_instruction(target_register_index: u32) -> u32 {
    (31 << 26) | (target_register_index << 21) | (19 << 1)
}

fn encode_move_from_machine_state_register_instruction(target_register_index: u32) -> u32 {
    (31 << 26) | (target_register_index << 21) | (83 << 1)
}

fn encode_move_from_special_purpose_register_instruction(
    target_register_index: u32,
    special_purpose_register_index: u32,
) -> u32 {
    (31 << 26) | (target_register_index << 21) | encode_special_purpose_register_field(special_purpose_register_index) | (339 << 1)
}

fn encode_move_from_segment_register_instruction(
    target_register_index: u32,
    segment_register_index: u32,
) -> u32 {
    (31 << 26) | (target_register_index << 21) | ((segment_register_index & 0xF) << 16) | (595 << 1)
}

fn encode_move_from_indexed_segment_register_instruction(
    target_register_index: u32,
    index_register_index: u32,
) -> u32 {
    (31 << 26) | (target_register_index << 21) | (index_register_index << 11) | (659 << 1)
}

fn encode_move_to_condition_register_fields_instruction(
    source_register_index: u32,
    condition_register_field_mask: u8,
) -> u32 {
    (31 << 26) | (source_register_index << 21) | (u32::from(condition_register_field_mask) << 12) | (144 << 1)
}

fn encode_move_condition_register_from_fixed_point_exception_register_instruction(destination_field_index: u32) -> u32 {
    (31 << 26) | (destination_field_index << 23) | (512 << 1)
}

fn encode_move_condition_register_field_instruction(
    destination_field_index: u32,
    source_field_index: u32,
) -> u32 {
    (19 << 26) | (destination_field_index << 23) | (source_field_index << 18)
}

fn encode_condition_register_logical_instruction(
    destination_bit_index: u32,
    left_source_bit_index: u32,
    right_source_bit_index: u32,
    secondary_opcode: u32,
) -> u32 {
    (19 << 26) | (destination_bit_index << 21) | (left_source_bit_index << 16) | (right_source_bit_index << 11) | (secondary_opcode << 1)
}

fn encode_isync_instruction() -> u32 {
    (19 << 26) | (150 << 1)
}

fn encode_return_from_interrupt_instruction() -> u32 {
    (19 << 26) | (50 << 1)
}

fn encode_system_call_instruction() -> u32 {
    17 << 26
}

fn encode_move_to_special_purpose_register_instruction(
    source_register_index: u32,
    special_purpose_register_index: u32,
) -> u32 {
    (31 << 26) | (source_register_index << 21) | encode_special_purpose_register_field(special_purpose_register_index) | (467 << 1)
}

fn encode_move_to_segment_register_instruction(
    source_register_index: u32,
    segment_register_index: u32,
) -> u32 {
    (31 << 26) | (source_register_index << 21) | ((segment_register_index & 0xF) << 16) | (210 << 1)
}

fn encode_move_to_indexed_segment_register_instruction(
    source_register_index: u32,
    index_register_index: u32,
) -> u32 {
    (31 << 26) | (source_register_index << 21) | (index_register_index << 11) | (242 << 1)
}

fn encode_move_to_machine_state_register_instruction(source_register_index: u32) -> u32 {
    (31 << 26) | (source_register_index << 21) | (146 << 1)
}

fn encode_sync_instruction() -> u32 {
    (31 << 26) | (598 << 1)
}

fn encode_eieio_instruction() -> u32 {
    (31 << 26) | (854 << 1)
}

const fn encode_bat_upper_register(
    effective_base_address: u32,
    block_length_mask: u32,
    supervisor_valid: bool,
    user_valid: bool,
) -> u32 {
    (effective_base_address & 0xFFFE_0000) | (block_length_mask << 2) | ((supervisor_valid as u32) << 1) | (user_valid as u32)
}

const fn encode_bat_lower_register(
    physical_base_address: u32,
    protection_bits: u32,
) -> u32 {
    (physical_base_address & 0xFFFE_0000) | protection_bits
}

const fn encode_page_translation_segment_register(
    supervisor_key: bool,
    user_key: bool,
    no_execute: bool,
    virtual_segment_id: u32,
) -> u32 {
    ((supervisor_key as u32) << 30) | ((user_key as u32) << 29) | ((no_execute as u32) << 28) | (virtual_segment_id & 0x00FF_FFFF)
}

fn seed_primary_page_table_entry_for_effective_address(
    machine: &mut GameCubeMachine,
    sdr1: u32,
    effective_address: u32,
    segment_register_value: u32,
    physical_base_address: u32,
    page_protection_bits: u32,
) {
    seed_page_table_entry_for_effective_address(
        machine,
        sdr1,
        effective_address,
        segment_register_value,
        false,
        physical_base_address,
        page_protection_bits,
    );
}

fn seed_secondary_page_table_entry_for_effective_address(
    machine: &mut GameCubeMachine,
    sdr1: u32,
    effective_address: u32,
    segment_register_value: u32,
    physical_base_address: u32,
    page_protection_bits: u32,
) {
    seed_page_table_entry_for_effective_address(
        machine,
        sdr1,
        effective_address,
        segment_register_value,
        true,
        physical_base_address,
        page_protection_bits,
    );
}

fn seed_page_table_entry_for_effective_address(
    machine: &mut GameCubeMachine,
    sdr1: u32,
    effective_address: u32,
    segment_register_value: u32,
    uses_secondary_hash: bool,
    physical_base_address: u32,
    page_protection_bits: u32,
) {
    let page_table_entry_address = page_table_entry_address(sdr1, effective_address, segment_register_value, uses_secondary_hash);
    machine
        .write_main_ram_u32(
            page_table_entry_address,
            encode_page_table_entry_word_0(effective_address, segment_register_value, uses_secondary_hash),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            page_table_entry_address + 4,
            encode_page_table_entry_word_1(physical_base_address, page_protection_bits),
        )
        .unwrap();
}

fn primary_page_table_entry_address(
    sdr1: u32,
    effective_address: u32,
    segment_register_value: u32,
) -> u32 {
    page_table_entry_address(sdr1, effective_address, segment_register_value, false)
}

fn secondary_page_table_entry_address(
    sdr1: u32,
    effective_address: u32,
    segment_register_value: u32,
) -> u32 {
    page_table_entry_address(sdr1, effective_address, segment_register_value, true)
}

fn page_table_entry_address(
    sdr1: u32,
    effective_address: u32,
    segment_register_value: u32,
    uses_secondary_hash: bool,
) -> u32 {
    let virtual_segment_id = segment_register_value & 0x00FF_FFFF;
    let page_index = (effective_address >> 12) & 0xFFFF;
    let primary_hash = ((virtual_segment_id & 0x7FFFF) ^ page_index) & 0x7FFFF;
    let hash_value = if uses_secondary_hash { (!primary_hash) & 0x7FFFF } else { primary_hash };
    let page_table_entry_group_index_mask = ((sdr1 & 0x1FF) << 10) | 0x3FF;
    (sdr1 & 0xFFFF_0000) | ((hash_value & page_table_entry_group_index_mask) << 6)
}

fn encode_page_table_entry_word_0(
    effective_address: u32,
    segment_register_value: u32,
    uses_secondary_hash: bool,
) -> u32 {
    let virtual_segment_id = segment_register_value & 0x00FF_FFFF;
    let abbreviated_page_index = (effective_address >> 22) & 0x3F;
    0x8000_0000 | (virtual_segment_id << 7) | ((uses_secondary_hash as u32) << 6) | abbreviated_page_index
}

const fn encode_page_table_entry_word_1(
    physical_base_address: u32,
    page_protection_bits: u32,
) -> u32 {
    (physical_base_address & 0xFFFF_F000) | page_protection_bits
}

fn encode_special_purpose_register_field(special_purpose_register_index: u32) -> u32 {
    ((special_purpose_register_index & 0x1F) << 16) | (((special_purpose_register_index >> 5) & 0x1F) << 11)
}

fn encode_branch_conditional_instruction(
    branch_options: u32,
    branch_condition_bit_index: u32,
    branch_target_offset: i16,
    absolute_addressing: bool,
    link: bool,
) -> u32 {
    assert_eq!(branch_target_offset & 0x3, 0);

    (16 << 26)
        | (branch_options << 21)
        | (branch_condition_bit_index << 16)
        | (u32::from(branch_target_offset as u16) & 0xFFFC)
        | (u32::from(absolute_addressing) << 1)
        | u32::from(link)
}
