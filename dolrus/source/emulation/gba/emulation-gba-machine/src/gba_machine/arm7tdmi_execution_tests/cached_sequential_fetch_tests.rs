use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;

use super::super::GbaMachine;
use super::execution_test_support::write_word;

#[test]
fn arm_self_modifying_code_uses_the_prefetched_branch_opcode_once_before_refetching() {
    const STORE_INSTRUCTION_ADDRESS: u32 = 0x0200_0000;
    const DECREMENT_INSTRUCTION_ADDRESS: u32 = STORE_INSTRUCTION_ADDRESS + 4;
    const BRANCH_INSTRUCTION_ADDRESS: u32 = STORE_INSTRUCTION_ADDRESS + 8;
    const STORE_HALFWORD_OPCODE: u32 = 0xE0C1_00B2;
    const DECREMENT_OPCODE: u32 = 0xE257_7001;
    const ORIGINAL_BRANCH_OPCODE: u32 = 0x1AFF_FFFD;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, STORE_INSTRUCTION_ADDRESS, STORE_HALFWORD_OPCODE);
    write_word(&mut machine, DECREMENT_INSTRUCTION_ADDRESS, DECREMENT_OPCODE);
    write_word(&mut machine, BRANCH_INSTRUCTION_ADDRESS, ORIGINAL_BRANCH_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, BRANCH_INSTRUCTION_ADDRESS)?;
            register_file.write_register(7, 2)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, STORE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    let store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let decrement_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(store_instruction_step.instruction_address(), STORE_INSTRUCTION_ADDRESS);
    assert_eq!(decrement_instruction_step.instruction_address(), DECREMENT_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.instruction_address(), BRANCH_INSTRUCTION_ADDRESS);
    assert_eq!(branch_instruction_step.opcode_bits(), ORIGINAL_BRANCH_OPCODE);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        DECREMENT_INSTRUCTION_ADDRESS + 8
    );
    assert_eq!(
        machine
            .memory_map
            .load(BRANCH_INSTRUCTION_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1AFF_0000
    );
}
