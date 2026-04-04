use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;

use super::super::GbaMachine;
use super::execution_test_support::write_word;

const OWNER_ROM_IRQ_THUNK_COPY_LOOP_START_ADDRESS: u32 = 0x0300_0C44;
const OWNER_ROM_IRQ_THUNK_COPY_LOOP_DESTINATION_ADDRESS: u32 = 0x0300_083C;
const OWNER_ROM_IRQ_THUNK_COPY_LOOP_MIRRORED_DESTINATION_ADDRESS: u32 = 0x0300_883C;
const OWNER_ROM_IRQ_THUNK_COPY_LOOP_SOURCE_HALFWORD_ADDRESS: u32 = 0x0300_7E6A;

const OWNER_ROM_IRQ_THUNK_COPY_LOOP_OPCODES: [u32; 9] = [
    0xE3A0_8004, // mov r8, #4
    0xE3A0_7004, // mov r7, #4
    0xE002_5003, // and r5, r2, r3
    0xE194_60B5, // ldrh r6, [r4, r5]
    0xE1A0_2F62, // ror r2, r2, #30
    0xE0C1_60B2, // strh r6, [r1], #2
    0xE257_7001, // subs r7, r7, #1
    0x1AFF_FFF9, // bne 0x03000C4C
    0xE258_8001, // subs r8, r8, #1
];

#[test]
fn owner_rom_irq_thunk_copy_loop_can_zero_the_mirrored_callback_literal_slot() {
    let mut machine = GbaMachine::new().unwrap();

    for (opcode_index, opcode) in OWNER_ROM_IRQ_THUNK_COPY_LOOP_OPCODES.into_iter().enumerate() {
        write_word(&mut machine, OWNER_ROM_IRQ_THUNK_COPY_LOOP_START_ADDRESS + (opcode_index as u32 * 4), opcode);
    }
    write_word(&mut machine, OWNER_ROM_IRQ_THUNK_COPY_LOOP_SOURCE_HALFWORD_ADDRESS & !0b11, 0x0000_29FC);

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, OWNER_ROM_IRQ_THUNK_COPY_LOOP_MIRRORED_DESTINATION_ADDRESS)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, 0x0000_0006)?;
            register_file.write_register(4, OWNER_ROM_IRQ_THUNK_COPY_LOOP_SOURCE_HALFWORD_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_IRQ_THUNK_COPY_LOOP_START_ADDRESS + 8)
        })
        .unwrap();

    for _instruction_index in 0..27 {
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    assert_eq!(
        machine
            .memory_map
            .load(OWNER_ROM_IRQ_THUNK_COPY_LOOP_DESTINATION_ADDRESS, Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .memory_map
            .load(OWNER_ROM_IRQ_THUNK_COPY_LOOP_DESTINATION_ADDRESS + 4, Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap(),
        0
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_IRQ_THUNK_COPY_LOOP_MIRRORED_DESTINATION_ADDRESS + 8
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(7).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(8).unwrap(), 3);
}
