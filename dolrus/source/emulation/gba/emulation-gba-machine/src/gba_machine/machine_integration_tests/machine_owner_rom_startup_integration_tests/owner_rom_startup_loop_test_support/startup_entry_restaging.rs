use emulation_arm_core::{
    ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmPrivilegeMode, ArmProgramStatusRegister,
};

use super::super::super::super::GbaMachine;
use super::super::super::machine_test_support::{read_word, write_halfword, write_word};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, OWNER_ROM_STARTUP_STACK_POINTER,
};
use super::super::owner_rom_startup_machine_state_support::seed_owner_rom_shared_startup_loop_entry_waitstate_surface;

const OWNER_ROM_REAL_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = 0x0300_7EE0;
const OWNER_ROM_REAL_STARTUP_ENTRY_SYSTEM_BANKED_LINK_REGISTER: u32 = 0x0801_7B07;
const OWNER_ROM_REAL_STARTUP_ENTRY_SUPERVISOR_STACK_POINTER: u32 = OWNER_ROM_REAL_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER + 0x100;
const OWNER_ROM_REAL_STARTUP_ENTRY_STACK_SURFACE_WORD_OFFSETS: [i32; 14] = [
    -0x20, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00, 0x04, 0x08, 0x0C, 0x10, 0x14,
];

pub(in super::super) fn stage_owner_rom_startup_entry_callback_return_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_COUNTER_VALUE: u32 = 0x0000_0096;
    const OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER: u32 = 0x0801_8B75;

    seed_owner_rom_startup_entry_shared_loop_carryover_surface(machine);
    seed_owner_rom_startup_entry_callback_return_restore_surface(machine);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, OWNER_ROM_SHARED_LOOP_CALLBACK_COUNTER_VALUE)?;
            register_file.write_register(1, 0x0000_0000)?;
            register_file.write_register(2, 0x0000_0000)?;
            register_file.write_register(3, OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER)?;
            register_file.write_register(8, OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS | 1)
        })
        .unwrap();
}

pub(in super::super) fn stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(machine: &mut GbaMachine) {
    stage_owner_rom_startup_entry_callback_return_surface(machine);
    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();
    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(machine);
    machine.arm7tdmi_sequential_fetch_queue.clear();
    machine.arm7tdmi_next_instruction_fetch_is_sequential = false;
}

pub(in super::super) fn stage_owner_rom_startup_entry_real_second_iteration_loop_front_reentry_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_REAL_STARTUP_ENTRY_REENTRY_LINK_REGISTER: u32 = 0x0801_7E29;
    const OWNER_ROM_REAL_STARTUP_ENTRY_REENTRY_PROGRAM_STATUS_REGISTER_BITS: u32 = 0x6000_003F;

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(machine);
    relocate_owner_rom_startup_entry_stack_surface_to_real_skip_bios_base(machine);

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.apply_cpsr(ArmProgramStatusRegister::from_bits(
                OWNER_ROM_REAL_STARTUP_ENTRY_REENTRY_PROGRAM_STATUS_REGISTER_BITS,
            ))?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_REAL_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_REAL_STARTUP_ENTRY_REENTRY_LINK_REGISTER)
        })
        .unwrap();
}

pub(in super::super) fn stage_owner_rom_startup_entry_real_current_loop_front_register_and_stack_reentry_surface(machine: &mut GbaMachine) {
    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(machine);
    relocate_owner_rom_startup_entry_stack_surface_to_real_skip_bios_base(machine);
}

pub(in super::super) fn stage_owner_rom_startup_entry_real_first_shared_loop_entry_surface(machine: &mut GbaMachine) {
    // Loaded skip-BIOS boot reaches the first shared-loop entry with the same live stack contents
    // as the seeded startup path, but anchored at the shallower real boot stack base.
    relocate_owner_rom_startup_entry_stack_surface_to_real_skip_bios_base(machine);
}

pub(in super::super) fn stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS: u32 = 0x0801_7E28;
    const OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
    const OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_FIRST_WORD_STARTUP_VALUE: u32 = 0x0000_0200;

    seed_owner_rom_startup_entry_banked_register_surface(machine);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS + 4)
        })
        .unwrap();
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x04,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1,
    );
    write_word(
        machine,
        OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS,
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
    );
    write_word(
        machine,
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_FIRST_WORD_STARTUP_VALUE,
    );
    write_halfword(machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4, 0x0000);
    write_halfword(machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6, 0x0000);
    seed_owner_rom_shared_startup_loop_entry_waitstate_surface(machine);
}

pub(in super::super) fn restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(machine: &mut GbaMachine) {
    machine.arm7tdmi_sequential_fetch_queue.clear();
    machine.arm7tdmi_game_pak_prefetch_state = None;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
}

pub(in super::super) fn align_owner_rom_startup_entry_second_iteration_reentry_link_register(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS | 1)
        })
        .unwrap();
}

fn seed_owner_rom_startup_entry_shared_loop_carryover_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS)?;
            register_file.write_register(5, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET)?;
            register_file.write_register(6, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS)?;
            register_file.write_register(7, 0x0000_0004)?;
            register_file.write_register(12, 0x0000_0000)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER)
        })
        .unwrap();

    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER, 0x0000_0000);
}

fn relocate_owner_rom_startup_entry_stack_surface_to_real_skip_bios_base(machine: &mut GbaMachine) {
    let synthetic_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    // Keep the staged contents identical while relocating them onto the real skip-BIOS stack base.
    for stack_slot_offset in OWNER_ROM_REAL_STARTUP_ENTRY_STACK_SURFACE_WORD_OFFSETS {
        let stack_slot_value = read_word(machine, synthetic_stack_pointer.wrapping_add_signed(stack_slot_offset));
        write_word(
            machine,
            OWNER_ROM_REAL_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER.wrapping_add_signed(stack_slot_offset),
            stack_slot_value,
        );
    }

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let current_program_status_register = register_file.program_status_register();
            let current_link_register = register_file.read_register(ARM_LINK_REGISTER_INDEX)?;
            let mut supervisor_program_status_register = current_program_status_register;
            supervisor_program_status_register.set_privilege_mode(ArmPrivilegeMode::Supervisor);

            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_REAL_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_REAL_STARTUP_ENTRY_SYSTEM_BANKED_LINK_REGISTER)?;
            register_file.apply_cpsr(supervisor_program_status_register)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_REAL_STARTUP_ENTRY_SUPERVISOR_STACK_POINTER)?;
            register_file.apply_cpsr(current_program_status_register)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, current_link_register)
        })
        .unwrap();
}

fn seed_owner_rom_startup_entry_banked_register_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
    const OWNER_ROM_STARTUP_ENTRY_SYSTEM_BANKED_LINK_REGISTER: u32 = 0x0801_7B07;
    const OWNER_ROM_STARTUP_ENTRY_SUPERVISOR_BANKED_LINK_REGISTER: u32 = OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2;
    const OWNER_ROM_STARTUP_ENTRY_SUPERVISOR_BANKED_SAVED_PROGRAM_STATUS_REGISTER_BITS: u32 = 0x0000_003F;

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let current_program_status_register = register_file.program_status_register();
            let current_link_register = register_file.read_register(ARM_LINK_REGISTER_INDEX)?;
            let mut supervisor_program_status_register = current_program_status_register;
            supervisor_program_status_register.set_privilege_mode(ArmPrivilegeMode::Supervisor);

            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_SYSTEM_BANKED_LINK_REGISTER)?;
            register_file.apply_cpsr(supervisor_program_status_register)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_SUPERVISOR_BANKED_LINK_REGISTER)?;
            register_file.set_saved_program_status_register(ArmProgramStatusRegister::from_bits(
                OWNER_ROM_STARTUP_ENTRY_SUPERVISOR_BANKED_SAVED_PROGRAM_STATUS_REGISTER_BITS,
            ))?;
            register_file.apply_cpsr(current_program_status_register)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, current_link_register)
        })
        .unwrap();
}

fn seed_owner_rom_startup_entry_callback_return_restore_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
    const OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER: u32 = 0x0801_8B75;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x20,
        OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER,
    );
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x1C, 0x0000_0000);
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x18, 0x0000_0000);
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x14,
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS,
    );
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x10,
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET,
    );
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x0C,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS,
    );
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x08, 0x0000_0004);
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x04,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1,
    );
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER, 0x0000_0000);
}
