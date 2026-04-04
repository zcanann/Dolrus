use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET};

use super::super::GbaMachine;
use super::execution_test_support::{write_halfword, write_word};

const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const ARM_STRH_R3_TO_R2_OPCODE: u32 = 0xE1C2_30B0;
const ARM_STR_R3_TO_R2_OPCODE: u32 = 0xE582_3000;
const ARM_STRB_R3_TO_R2_PLUS_1_OPCODE: u32 = 0xE5C2_3001;
const ARM_MOV_R4_IMMEDIATE_4_OPCODE: u32 = 0xE3A0_4004;
const THUMB_STR_R2_TO_R3_OPCODE: u16 = 0x601A;
const THUMB_STRH_R2_TO_R3_OPCODE: u16 = 0x801A;
const THUMB_STRB_R2_TO_R3_PLUS_1_OPCODE: u16 = 0x705A;
const THUMB_MOV_R4_IMMEDIATE_4_OPCODE: u16 = 0x2404;

#[test]
fn arm_hidden_exwaitcnt_halfword_write_updates_the_following_ewram_fetch_timing() {
    let (baseline_step_cycle_counts, baseline_machine) = execute_arm_hidden_exwaitcnt_halfword_write_sequence(0x0D00);
    let (rewritten_step_cycle_counts, rewritten_machine) = execute_arm_hidden_exwaitcnt_halfword_write_sequence(0x0C00);

    assert_eq!(baseline_step_cycle_counts[0], rewritten_step_cycle_counts[0]);
    assert_eq!(baseline_step_cycle_counts[1], 6);
    assert_eq!(rewritten_step_cycle_counts[1], 8);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00);
    assert_eq!(
        rewritten_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
}

#[test]
fn arm_hidden_exwaitcnt_word_write_updates_the_following_ewram_fetch_timing_without_overwriting_the_low_halfword() {
    let (baseline_step_cycle_counts, baseline_machine) = execute_arm_hidden_exwaitcnt_word_write_sequence(0x0D00_ABCD);
    let (rewritten_step_cycle_counts, rewritten_machine) = execute_arm_hidden_exwaitcnt_word_write_sequence(0x0C00_ABCD);

    assert_eq!(baseline_step_cycle_counts[0], rewritten_step_cycle_counts[0]);
    assert_eq!(baseline_step_cycle_counts[1], 6);
    assert_eq!(rewritten_step_cycle_counts[1], 8);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00);
    assert_eq!(
        rewritten_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
}

#[test]
fn thumb_hidden_exwaitcnt_halfword_write_updates_the_following_ewram_fetch_timing() {
    let (baseline_step_cycle_counts, baseline_machine) = execute_thumb_hidden_exwaitcnt_halfword_write_sequence(0x0D00);
    let (rewritten_step_cycle_counts, rewritten_machine) = execute_thumb_hidden_exwaitcnt_halfword_write_sequence(0x0C00);

    assert_eq!(baseline_step_cycle_counts[0], rewritten_step_cycle_counts[0]);
    assert_eq!(baseline_step_cycle_counts[1], 3);
    assert_eq!(rewritten_step_cycle_counts[1], 4);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00);
    assert_eq!(
        rewritten_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
}

#[test]
fn thumb_hidden_exwaitcnt_word_write_updates_the_following_ewram_fetch_timing_without_overwriting_the_low_halfword() {
    let (baseline_step_cycle_counts, baseline_machine) = execute_thumb_hidden_exwaitcnt_word_write_sequence(0x0D00_ABCD);
    let (rewritten_step_cycle_counts, rewritten_machine) = execute_thumb_hidden_exwaitcnt_word_write_sequence(0x0C00_ABCD);

    assert_eq!(baseline_step_cycle_counts[0], rewritten_step_cycle_counts[0]);
    assert_eq!(baseline_step_cycle_counts[1], 3);
    assert_eq!(rewritten_step_cycle_counts[1], 4);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0C00);
    assert_eq!(
        rewritten_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
}

#[test]
fn arm_hidden_exwaitcnt_high_byte_write_is_ignored_and_preserves_the_following_ewram_fetch_timing() {
    let (baseline_step_cycle_counts, baseline_machine) = execute_arm_hidden_exwaitcnt_high_byte_write_sequence(0x00);
    let (rewritten_step_cycle_counts, rewritten_machine) = execute_arm_hidden_exwaitcnt_high_byte_write_sequence(0x0C);

    assert_eq!(baseline_step_cycle_counts[0], rewritten_step_cycle_counts[0]);
    assert_eq!(baseline_step_cycle_counts[1], 6);
    assert_eq!(rewritten_step_cycle_counts[1], 6);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(
        rewritten_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
}

#[test]
fn thumb_hidden_exwaitcnt_high_byte_write_is_ignored_and_preserves_the_following_ewram_fetch_timing() {
    let (baseline_step_cycle_counts, baseline_machine) = execute_thumb_hidden_exwaitcnt_high_byte_write_sequence(0x00);
    let (rewritten_step_cycle_counts, rewritten_machine) = execute_thumb_hidden_exwaitcnt_high_byte_write_sequence(0x0C);

    assert_eq!(baseline_step_cycle_counts[0], rewritten_step_cycle_counts[0]);
    assert_eq!(baseline_step_cycle_counts[1], 3);
    assert_eq!(rewritten_step_cycle_counts[1], 3);
    assert_eq!(read_hidden_exwaitcnt_halfword(&baseline_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(read_hidden_exwaitcnt_halfword(&rewritten_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(
        rewritten_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
}

fn execute_arm_hidden_exwaitcnt_halfword_write_sequence(written_value: u16) -> ([u32; 2], GbaMachine) {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GBA_EWRAM_START_ADDRESS;
    write_word(&mut machine, instruction_address, ARM_STRH_R3_TO_R2_OPCODE);
    write_word(&mut machine, instruction_address + 4, ARM_MOV_R4_IMMEDIATE_4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))?;
            register_file.write_register(3, u32::from(written_value))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let first_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let second_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    ([first_step.cycle_count(), second_step.cycle_count()], machine)
}

fn execute_arm_hidden_exwaitcnt_word_write_sequence(written_value: u32) -> ([u32; 2], GbaMachine) {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GBA_EWRAM_START_ADDRESS + 0x20;
    write_word(&mut machine, instruction_address, ARM_STR_R3_TO_R2_OPCODE);
    write_word(&mut machine, instruction_address + 4, ARM_MOV_R4_IMMEDIATE_4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET))?;
            register_file.write_register(3, written_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let first_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let second_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    ([first_step.cycle_count(), second_step.cycle_count()], machine)
}

fn execute_arm_hidden_exwaitcnt_high_byte_write_sequence(written_value: u8) -> ([u32; 2], GbaMachine) {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GBA_EWRAM_START_ADDRESS + 0x60;
    write_word(&mut machine, instruction_address, ARM_STRB_R3_TO_R2_PLUS_1_OPCODE);
    write_word(&mut machine, instruction_address + 4, ARM_MOV_R4_IMMEDIATE_4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))?;
            register_file.write_register(3, u32::from(written_value))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let first_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let second_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    ([first_step.cycle_count(), second_step.cycle_count()], machine)
}

fn execute_thumb_hidden_exwaitcnt_halfword_write_sequence(written_value: u16) -> ([u32; 2], GbaMachine) {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GBA_EWRAM_START_ADDRESS + 0x40;
    write_halfword(&mut machine, instruction_address, THUMB_STRH_R2_TO_R3_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_MOV_R4_IMMEDIATE_4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(2, u32::from(written_value))?;
            register_file.write_register(3, GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let first_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let second_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    ([first_step.cycle_count(), second_step.cycle_count()], machine)
}

fn execute_thumb_hidden_exwaitcnt_word_write_sequence(written_value: u32) -> ([u32; 2], GbaMachine) {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GBA_EWRAM_START_ADDRESS + 0x60;
    write_halfword(&mut machine, instruction_address, THUMB_STR_R2_TO_R3_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_MOV_R4_IMMEDIATE_4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(2, written_value)?;
            register_file.write_register(3, GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let first_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let second_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    ([first_step.cycle_count(), second_step.cycle_count()], machine)
}

fn execute_thumb_hidden_exwaitcnt_high_byte_write_sequence(written_value: u8) -> ([u32; 2], GbaMachine) {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GBA_EWRAM_START_ADDRESS + 0x80;
    write_halfword(&mut machine, instruction_address, THUMB_STRB_R2_TO_R3_PLUS_1_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_MOV_R4_IMMEDIATE_4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(2, u32::from(written_value))?;
            register_file.write_register(3, GBA_IO_START_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let first_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let second_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    ([first_step.cycle_count(), second_step.cycle_count()], machine)
}

fn read_hidden_exwaitcnt_halfword(
    machine: &GbaMachine,
    register_offset: u16,
) -> u16 {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| register_bank.read_halfword(u32::from(register_offset)))
        .unwrap()
}
