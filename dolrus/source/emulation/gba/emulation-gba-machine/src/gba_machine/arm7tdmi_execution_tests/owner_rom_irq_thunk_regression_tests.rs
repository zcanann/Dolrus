use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::GbaMachine;
use super::execution_test_support::{write_halfword, write_word};

const OWNER_ROM_STACK_FRAME_CHAIN_PROGRAM_ADDRESS: u32 = 0x0200_1000;
const OWNER_ROM_STACK_FRAME_CHAIN_STACK_POINTER: u32 = 0x0300_7DD2;
const OWNER_ROM_STACK_FRAME_CHAIN_FRAME_POINTER: u32 = 0x0300_7E1A;
const OWNER_ROM_STACK_FRAME_CHAIN_LOCAL_SLOT_ALIGNED_ADDRESS: u32 = 0x0300_7DE4;
const OWNER_ROM_STACK_FRAME_CHAIN_LOCAL_SLOT_MISALIGNED_ADDRESS: u32 = 0x0300_7DE6;

const OWNER_ROM_STACK_FRAME_CHAIN_OPCODES: [u32; 5] = [
    0xE92D_0FF0, // stmdb r13!, {r4-r11}
    0xE8BD_0FF0, // ldmia r13!, {r4-r11}
    0xE24B_202C, // sub r2, r11, #0x2C
    0xE50B_2034, // str r2, [r11, -#0x34]
    0xE51B_2034, // ldr r2, [r11, -#0x34]
];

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

const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS: u32 = 0x0200_1200;
const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS: u32 = 0x0200_1300;
const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER: u32 = 0x0300_7E42;
const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_RETURN_ADDRESS: u32 = OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + 0x0C;
const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_PUSHED_LINK_REGISTER_VALUE: u32 = 0x0803_D265;
const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_BANKED_IRQ_STACK_POINTER: u32 = 0x0300_7F74;
const OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS: u32 = 0x0200_1400;
const OWNER_ROM_THUMB_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER: u32 = 0x0300_7E42;
const OWNER_ROM_THUMB_STACK_POINTER_CHAIN_OUTER_RETURN_ADDRESS: u32 = 0x0802_7729;
const OWNER_ROM_THUMB_STACK_POINTER_CHAIN_INNER_RETURN_ADDRESS: u32 = 0x0802_7DEB;

const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_OPCODES: [u32; 5] = [
    0xE92D_D870, // stmdb r13!, {r4-r6, r11-r12, r14-r15}
    0xE24D_D008, // sub r13, r13, #0x8
    0xE12F_FF10, // bx r0
    0xE1A0_C00D, // mov r12, r13
    0xE24C_B004, // sub r11, r12, #0x4
];

const OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_OPCODES: [u16; 3] = [
    0xB500, // push {lr}
    0xBC02, // pop {r1}
    0x4710, // bx r2
];

const OWNER_ROM_THUMB_STACK_POINTER_CHAIN_OPCODES: [u16; 6] = [
    0xB530, // push {r4, r5, lr}
    0xB570, // push {r4, r5, r6, lr}
    0xBC70, // pop {r4, r5, r6}
    0xBC01, // pop {r0}
    0xBC30, // pop {r4, r5}
    0xBC01, // pop {r0}
];

const OWNER_ROM_IRQ_THUNK_UNMAPPED_STORE_REPRO_ARM_OPCODES: [u32; 11] = [
    0xE92D_D870, // stmdb r13!, {r4-r6, r11-r12, r14-r15}
    0xE24D_D008, // sub r13, r13, #0x8
    0xE12F_FF10, // bx r0
    0xE1A0_C00D, // mov r12, r13
    0xE24C_B004, // sub r11, r12, #0x4
    0xE92D_0FF0, // stmdb r13!, {r4-r11}
    0xE8BD_0FF0, // ldmia r13!, {r4-r11}
    0xE24B_202C, // sub r2, r11, #0x2C
    0xE50B_2034, // str r2, [r11, -#0x34]
    0xE51B_2034, // ldr r2, [r11, -#0x34]
    0xE582_0000, // str r0, [r2]
];

#[test]
fn owner_rom_stack_frame_chain_preserves_the_misaligned_frame_pointer_and_rotated_local_word_load() {
    let mut machine = GbaMachine::new().unwrap();

    for (opcode_index, opcode) in OWNER_ROM_STACK_FRAME_CHAIN_OPCODES.into_iter().enumerate() {
        write_word(&mut machine, OWNER_ROM_STACK_FRAME_CHAIN_PROGRAM_ADDRESS + (opcode_index as u32 * 4), opcode);
    }

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0x1111_1111)?;
            register_file.write_register(5, 0x2222_2222)?;
            register_file.write_register(6, 0x3333_3333)?;
            register_file.write_register(7, 0x4444_4444)?;
            register_file.write_register(8, 0x5555_5555)?;
            register_file.write_register(9, 0x6666_6666)?;
            register_file.write_register(10, 0x7777_7777)?;
            register_file.write_register(11, OWNER_ROM_STACK_FRAME_CHAIN_FRAME_POINTER)?;
            register_file.write_register(13, OWNER_ROM_STACK_FRAME_CHAIN_STACK_POINTER)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STACK_FRAME_CHAIN_PROGRAM_ADDRESS + 8)
        })
        .unwrap();

    for _instruction_index in 0..OWNER_ROM_STACK_FRAME_CHAIN_OPCODES.len() {
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    assert_eq!(
        machine
            .memory_map
            .load(OWNER_ROM_STACK_FRAME_CHAIN_STACK_POINTER - 0x6, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        OWNER_ROM_STACK_FRAME_CHAIN_FRAME_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(11).unwrap(),
        OWNER_ROM_STACK_FRAME_CHAIN_FRAME_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(13).unwrap(),
        OWNER_ROM_STACK_FRAME_CHAIN_STACK_POINTER
    );
    assert_eq!(
        machine
            .memory_map
            .load(OWNER_ROM_STACK_FRAME_CHAIN_LOCAL_SLOT_ALIGNED_ADDRESS, Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap(),
        0x0300_7DEE
    );
    assert_eq!(
        machine
            .memory_map
            .load(OWNER_ROM_STACK_FRAME_CHAIN_LOCAL_SLOT_MISALIGNED_ADDRESS, Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap(),
        0x7DEE_0300
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x7DEE_0300);
}

#[test]
fn owner_rom_irq_thunk_cross_mode_stack_pointer_chain_preserves_the_frame_base() {
    let mut machine = GbaMachine::new().unwrap();

    for (opcode_index, opcode) in OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_OPCODES
        .into_iter()
        .enumerate()
    {
        write_word(
            &mut machine,
            OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + (opcode_index as u32 * 4),
            opcode,
        );
    }
    for (opcode_index, opcode) in OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_OPCODES
        .into_iter()
        .enumerate()
    {
        write_halfword(
            &mut machine,
            OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS + (opcode_index as u32 * 2),
            opcode,
        );
    }

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS | 1)?;
            register_file.write_register(2, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_RETURN_ADDRESS)?;
            register_file.write_register(4, 0x1111_1111)?;
            register_file.write_register(5, 0x2222_2222)?;
            register_file.write_register(6, 0x3333_3333)?;
            register_file.write_register(11, 0x4444_4444)?;
            register_file.write_register(12, 0x5555_5555)?;
            register_file.write_register(13, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_PUSHED_LINK_REGISTER_VALUE)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + 8,
            )
        })
        .unwrap();

    let push_stack_frame_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(push_stack_frame_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(
        push_stack_frame_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(13).unwrap(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER - 0x1C
    );

    let reserve_local_slot_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(reserve_local_slot_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(
        reserve_local_slot_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + 4
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E1E);

    let branch_to_thumb_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(branch_to_thumb_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(
        branch_to_thumb_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + 8
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );

    let thumb_push_link_register_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(thumb_push_link_register_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        thumb_push_link_register_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E1A);

    let thumb_pop_link_register_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(thumb_pop_link_register_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        thumb_pop_link_register_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS + 2
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E1E);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_PUSHED_LINK_REGISTER_VALUE
    );

    let branch_back_to_arm_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(branch_back_to_arm_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        branch_back_to_arm_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS + 4
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );

    let move_stack_pointer_to_frame_base_source_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(move_stack_pointer_to_frame_base_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(
        move_stack_pointer_to_frame_base_source_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_RETURN_ADDRESS
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x0300_7E1E);

    let derive_frame_base_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(derive_frame_base_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(
        derive_frame_base_step.instruction_address(),
        OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_RETURN_ADDRESS + 4
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(11).unwrap(), 0x0300_7E1A);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E1E);
}

#[test]
fn owner_rom_irq_thunk_cross_mode_stack_pointer_chain_uses_the_system_stack_without_corrupting_irq_sp() {
    let mut machine = GbaMachine::new().unwrap();

    for (opcode_index, opcode) in OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_OPCODES
        .into_iter()
        .enumerate()
    {
        write_word(
            &mut machine,
            OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + (opcode_index as u32 * 4),
            opcode,
        );
    }
    for (opcode_index, opcode) in OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_OPCODES
        .into_iter()
        .enumerate()
    {
        write_halfword(
            &mut machine,
            OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS + (opcode_index as u32 * 2),
            opcode,
        );
    }

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0x0800_0010)?;
            register_file.write_register(13, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_BANKED_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(0, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS | 1)?;
            register_file.write_register(2, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_RETURN_ADDRESS)?;
            register_file.write_register(4, 0x1111_1111)?;
            register_file.write_register(5, 0x2222_2222)?;
            register_file.write_register(6, 0x3333_3333)?;
            register_file.write_register(11, 0x4444_4444)?;
            register_file.write_register(12, 0x5555_5555)?;
            register_file.write_register(13, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_PUSHED_LINK_REGISTER_VALUE)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + 8,
            )
        })
        .unwrap();

    for _instruction_index in 0..8 {
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    assert_eq!(machine.arm7tdmi_register_file().read_register(11).unwrap(), 0x0300_7E1A);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x0300_7E1E);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E1E);

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            assert_eq!(
                register_file.read_register(13)?,
                OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_BANKED_IRQ_STACK_POINTER
            );
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            assert_eq!(register_file.read_register(13)?, 0x0300_7E1E);
            Ok(())
        })
        .unwrap();
}

#[test]
fn owner_rom_thumb_stack_pointer_chain_preserves_the_incoming_misaligned_stack_pointer() {
    let mut machine = GbaMachine::new().unwrap();

    for (opcode_index, opcode) in OWNER_ROM_THUMB_STACK_POINTER_CHAIN_OPCODES
        .into_iter()
        .enumerate()
    {
        write_halfword(
            &mut machine,
            OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS + (opcode_index as u32 * 2),
            opcode,
        );
    }

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(4, 0x4444_4444)?;
            register_file.write_register(5, 0x5555_5555)?;
            register_file.write_register(6, 0x6666_6666)?;
            register_file.write_register(13, OWNER_ROM_THUMB_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_THUMB_STACK_POINTER_CHAIN_OUTER_RETURN_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS + 4)
        })
        .unwrap();

    let outer_push_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(outer_push_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(outer_push_step.instruction_address(), OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E36);
    assert_eq!(
        machine
            .memory_map
            .load(0x0300_7E34, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x4444_4444
    );
    assert_eq!(
        machine
            .memory_map
            .load(0x0300_7E38, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5555_5555
    );
    assert_eq!(
        machine
            .memory_map
            .load(0x0300_7E3C, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_OUTER_RETURN_ADDRESS
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0x1111_1111)?;
            register_file.write_register(5, 0x2222_2222)?;
            register_file.write_register(6, 0x3333_3333)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_THUMB_STACK_POINTER_CHAIN_INNER_RETURN_ADDRESS)
        })
        .unwrap();

    let inner_push_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(inner_push_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(inner_push_step.instruction_address(), OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS + 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E26);
    assert_eq!(
        machine
            .memory_map
            .load(0x0300_7E24, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1111_1111
    );
    assert_eq!(
        machine
            .memory_map
            .load(0x0300_7E28, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x2222_2222
    );
    assert_eq!(
        machine
            .memory_map
            .load(0x0300_7E2C, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x3333_3333
    );
    assert_eq!(
        machine
            .memory_map
            .load(0x0300_7E30, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_INNER_RETURN_ADDRESS
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xDEAD_BEEF)?;
            register_file.write_register(4, 0xAAAA_AAAA)?;
            register_file.write_register(5, 0xBBBB_BBBB)?;
            register_file.write_register(6, 0xCCCC_CCCC)
        })
        .unwrap();

    let inner_pop_registers_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(inner_pop_registers_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        inner_pop_registers_step.instruction_address(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS + 4
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x3333_3333);

    let inner_pop_return_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(inner_pop_return_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        inner_pop_return_step.instruction_address(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS + 6
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E36);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_INNER_RETURN_ADDRESS
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0xDDDD_DDDD)?;
            register_file.write_register(5, 0xEEEE_EEEE)
        })
        .unwrap();

    let outer_pop_registers_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(outer_pop_registers_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        outer_pop_registers_step.instruction_address(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS + 8
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E3E);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x4444_4444);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 0x5555_5555);

    let outer_pop_return_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(outer_pop_return_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        outer_pop_return_step.instruction_address(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_START_ADDRESS + 10
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(13).unwrap(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_THUMB_STACK_POINTER_CHAIN_OUTER_RETURN_ADDRESS
    );
}

#[test]
fn owner_rom_irq_thunk_reproduces_the_unmapped_rotated_store_address_without_corrupting_irq_sp() {
    let mut machine = GbaMachine::new().unwrap();

    for (opcode_index, opcode) in OWNER_ROM_IRQ_THUNK_UNMAPPED_STORE_REPRO_ARM_OPCODES
        .into_iter()
        .enumerate()
    {
        write_word(
            &mut machine,
            OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + (opcode_index as u32 * 4),
            opcode,
        );
    }
    for (opcode_index, opcode) in OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_OPCODES
        .into_iter()
        .enumerate()
    {
        write_halfword(
            &mut machine,
            OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS + (opcode_index as u32 * 2),
            opcode,
        );
    }

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0x0800_0010)?;
            register_file.write_register(13, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_INITIAL_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_BANKED_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(0, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_THUMB_START_ADDRESS | 1)?;
            register_file.write_register(2, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_RETURN_ADDRESS)?;
            register_file.write_register(4, 0x1111_1111)?;
            register_file.write_register(5, 0x2222_2222)?;
            register_file.write_register(6, 0x3333_3333)?;
            register_file.write_register(7, 0x4444_4444)?;
            register_file.write_register(8, 0x5555_5555)?;
            register_file.write_register(9, 0x6666_6666)?;
            register_file.write_register(10, 0x7777_7777)?;
            register_file.write_register(11, 0x8888_8888)?;
            register_file.write_register(12, 0x9999_9999)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_PUSHED_LINK_REGISTER_VALUE)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_ARM_START_ADDRESS + 8,
            )
        })
        .unwrap();

    for _instruction_index in 0..13 {
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    assert_eq!(machine.arm7tdmi_register_file().read_register(11).unwrap(), 0x0300_7E1A);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x0300_7E1E);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), 0x0300_7E1E);
    assert_eq!(
        machine
            .memory_map
            .load(OWNER_ROM_STACK_FRAME_CHAIN_LOCAL_SLOT_ALIGNED_ADDRESS, Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap(),
        0x0300_7DEE
    );
    assert_eq!(
        machine
            .memory_map
            .load(OWNER_ROM_STACK_FRAME_CHAIN_LOCAL_SLOT_MISALIGNED_ADDRESS, Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap(),
        0x7DEE_0300
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x7DEE_0300);

    let error = machine.execute_next_arm7tdmi_instruction().unwrap_err();
    assert!(
        error
            .message()
            .contains("address 0x7DEE0300 is not mapped to a bus device")
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            assert_eq!(
                register_file.read_register(13)?,
                OWNER_ROM_IRQ_THUNK_STACK_POINTER_CHAIN_BANKED_IRQ_STACK_POINTER
            );
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            assert_eq!(register_file.read_register(13)?, 0x0300_7E1E);
            Ok(())
        })
        .unwrap();
}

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
