use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};
use emulation_gba_io::{
    GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
};

use super::super::super::GbaMachine;
use super::super::machine_test_support::{write_halfword, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS,
    OWNER_ROM_IO_BASE_ADDRESS, OWNER_ROM_IRQ_STACK_POINTER, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS,
    OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS,
    OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER,
    OWNER_ROM_RETURN_SENTINEL_ADDRESS, OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS, OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS, OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS,
    OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS,
    OWNER_ROM_STACK_POINTER, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS,
    OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STACK_POINTER, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
    OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS,
};

const OWNER_ROM_NO_BIOS_IRQ_HANDLER_PUSH_LINK_REGISTER_OPCODE: u32 = 0xE92D_4000;
const OWNER_ROM_NO_BIOS_IRQ_HANDLER_LINK_REGISTER_CALLBACK_RETURN_OPCODE: u32 = 0xE28F_E004;
const OWNER_ROM_NO_BIOS_IRQ_HANDLER_LOAD_CALLBACK_POINTER_OPCODE: u32 = 0xE59F_0008;
const OWNER_ROM_NO_BIOS_IRQ_HANDLER_BRANCH_TO_CALLBACK_OPCODE: u32 = 0xE12F_FF10;
const OWNER_ROM_NO_BIOS_IRQ_HANDLER_POP_LINK_REGISTER_OPCODE: u32 = 0xE8BD_4000;
const OWNER_ROM_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE: u32 = 0xE12F_FF1E;
const OWNER_ROM_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_OFFSET: u32 = 24;

pub(super) fn initialize_owner_rom_blank_save_entry(machine: &mut GbaMachine) {
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, OWNER_ROM_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS + 4)
        })
        .unwrap();
}

pub(super) fn initialize_owner_rom_startup_entry(machine: &mut GbaMachine) {
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, OWNER_ROM_STARTUP_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, OWNER_ROM_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS + 4)
        })
        .unwrap();
}

pub(super) fn initialize_owner_rom_follow_on_startup_state(machine: &mut GbaMachine) {
    seed_owner_rom_follow_on_startup_memory_state(machine);
    initialize_owner_rom_startup_entry(machine);
}

pub(super) fn seed_owner_rom_follow_on_startup_memory_state(machine: &mut GbaMachine) {
    initialize_allocator_stub_state(machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, 0xDEAD_BEEF);
    write_word(machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_word(machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS, 0);
    write_halfword(machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, 0x0000);
    fill_owner_rom_runtime_descriptors(machine, 0xFF);
    seed_owner_rom_post_blank_save_allocation(machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
}

pub(super) fn initialize_owner_rom_hardware_setup_startup_state(machine: &mut GbaMachine) {
    seed_owner_rom_hardware_setup_memory_state(machine);
    initialize_owner_rom_startup_entry(machine);
}

pub(super) fn seed_owner_rom_hardware_setup_memory_state(machine: &mut GbaMachine) {
    seed_owner_rom_follow_on_startup_memory_state(machine);
    write_word(machine, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0)
        .unwrap();
    write_halfword(machine, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS, 0);
    write_halfword(machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET), 0);
    write_halfword(machine, OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET), 0);
    write_halfword(machine, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS, 0);
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, 0xFF)
        .unwrap();
}

pub(super) fn initialize_owner_rom_shared_startup_loop_entry_state(machine: &mut GbaMachine) {
    const OWNER_ROM_SHARED_LOOP_ENTRY_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;

    initialize_owner_rom_hardware_setup_startup_state(machine);
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS,
    );
    write_word(
        machine,
        OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS,
        OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER,
    );
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, 0x7F)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER)?;
            register_file.write_register(1, 0x0000_0001)?;
            register_file.write_register(2, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS)?;
            register_file.write_register(3, OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_SHARED_LOOP_ENTRY_STACK_POINTER)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS + 4)
        })
        .unwrap();
    write_word(machine, OWNER_ROM_SHARED_LOOP_ENTRY_STACK_POINTER, 0x0000_0000);
}

pub(super) fn seed_owner_rom_shared_startup_loop_entry_waitstate_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_SHARED_LOOP_ENTRY_WAITCNT_HALFWORD: u16 = 0x4014;
    const OWNER_ROM_SHARED_LOOP_ENTRY_HIDDEN_EXWAITCNT_LO_HALFWORD: u16 = 0x0020;
    const OWNER_ROM_SHARED_LOOP_ENTRY_HIDDEN_EXWAITCNT_HI_HALFWORD: u16 = 0x0D00;

    write_halfword(
        machine,
        OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET),
        OWNER_ROM_SHARED_LOOP_ENTRY_WAITCNT_HALFWORD,
    );
    write_halfword(
        machine,
        OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        OWNER_ROM_SHARED_LOOP_ENTRY_HIDDEN_EXWAITCNT_LO_HALFWORD,
    );
    write_halfword(
        machine,
        OWNER_ROM_IO_BASE_ADDRESS + u32::from(GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        OWNER_ROM_SHARED_LOOP_ENTRY_HIDDEN_EXWAITCNT_HI_HALFWORD,
    );
}

pub(super) fn stage_owner_rom_no_bios_irq_handler_callback_thunk(machine: &mut GbaMachine) {
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_PUSH_LINK_REGISTER_OPCODE,
    );
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + 4,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_LINK_REGISTER_CALLBACK_RETURN_OPCODE,
    );
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + 8,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_LOAD_CALLBACK_POINTER_OPCODE,
    );
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + 12,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_BRANCH_TO_CALLBACK_OPCODE,
    );
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + 16,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_POP_LINK_REGISTER_OPCODE,
    );
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + 20,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE,
    );
    write_word(
        machine,
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + OWNER_ROM_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_OFFSET,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
    );
}

pub(super) fn initialize_allocator_stub_state(
    machine: &mut GbaMachine,
    next_pointer: u32,
) {
    write_word(machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, next_pointer);
}

pub(super) fn step_machine_until_current_instruction_address(
    machine: &mut GbaMachine,
    target_instruction_address: u32,
    max_instruction_count: usize,
) -> bool {
    for _instruction_index in 0..max_instruction_count {
        if machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address) {
            return true;
        }

        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address)
}

pub(super) fn step_machine_until_current_instruction_address_with_previous_address(
    machine: &mut GbaMachine,
    target_instruction_address: u32,
    max_instruction_count: usize,
) -> Option<u32> {
    let mut previous_instruction_address = None;

    for _instruction_index in 0..max_instruction_count {
        let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();

        if current_instruction_address == Some(target_instruction_address) {
            return previous_instruction_address;
        }

        previous_instruction_address = current_instruction_address;
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    if machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address) {
        previous_instruction_address
    } else {
        None
    }
}

pub(super) fn step_machine_until_stack_pointer_with_previous_and_current_instruction_addresses(
    machine: &mut GbaMachine,
    target_stack_pointer: u32,
    max_instruction_count: usize,
) -> Option<(Option<u32>, Option<u32>)> {
    let mut previous_instruction_address = None;

    for _instruction_index in 0..max_instruction_count {
        let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();
        let current_stack_pointer = machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap();

        if current_stack_pointer == target_stack_pointer {
            return Some((previous_instruction_address, current_instruction_address));
        }

        previous_instruction_address = current_instruction_address;
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();
    let current_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    if current_stack_pointer == target_stack_pointer {
        Some((previous_instruction_address, current_instruction_address))
    } else {
        None
    }
}

pub(super) fn step_machine_until_register_value_with_previous_and_current_instruction_addresses(
    machine: &mut GbaMachine,
    register_index: usize,
    target_register_value: u32,
    max_instruction_count: usize,
) -> Option<(Option<u32>, Option<u32>)> {
    let mut previous_instruction_address = None;

    for _instruction_index in 0..max_instruction_count {
        let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();
        let current_register_value = machine
            .arm7tdmi_register_file()
            .read_register(register_index)
            .unwrap();

        if current_register_value == target_register_value {
            return Some((previous_instruction_address, current_instruction_address));
        }

        previous_instruction_address = current_instruction_address;
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();
    let current_register_value = machine
        .arm7tdmi_register_file()
        .read_register(register_index)
        .unwrap();

    if current_register_value == target_register_value {
        Some((previous_instruction_address, current_instruction_address))
    } else {
        None
    }
}

pub(super) fn step_machine_until_current_instruction_address_with_machine_steps(
    machine: &mut GbaMachine,
    target_instruction_address: u32,
    max_step_count: usize,
    step_cycle_count: u32,
) -> bool {
    for _step_index in 0..max_step_count {
        if machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address) {
            return true;
        }

        machine.step(step_cycle_count).unwrap();
    }

    machine.runtime_state().unwrap().current_instruction_address() == Some(target_instruction_address)
}

fn fill_owner_rom_runtime_descriptors(
    machine: &mut GbaMachine,
    value: u8,
) {
    for descriptor_address in [
        OWNER_ROM_RUNTIME_DESCRIPTOR_0_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_1_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_2_ADDRESS,
        OWNER_ROM_RUNTIME_DESCRIPTOR_3_ADDRESS,
    ] {
        machine.memory_map.write_u8(descriptor_address, value).unwrap();
        machine
            .memory_map
            .write_u8(descriptor_address + 1, value)
            .unwrap();
    }
}

fn seed_owner_rom_post_blank_save_allocation(machine: &mut GbaMachine) {
    write_word(machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(
        machine,
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT - 4,
        0x5566_7788,
    );
}
