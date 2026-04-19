use crate::GbaCartridgeEepromCommandState;
use emulation_arm_core::ArmProgramStatusRegister;
use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GbaIoRegisterBank};

use super::super::owner_rom_startup_loop_test_support::{
    build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers,
    build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers_and_startup_waitstate_surface,
    stage_owner_rom_startup_entry_real_first_shared_loop_entry_surface,
};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address_with_previous_address;
use super::super::owner_rom_startup_rom_support::{OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS};
use super::*;

fn assert_owner_rom_no_bios_irq_handler_window_matches_staged_callback_thunk(machine: &GbaMachine) {
    let actual_window_words = (0..7usize)
        .map(|window_word_index| read_word(machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + (window_word_index as u32 * 4)))
        .collect::<Vec<_>>();

    assert_eq!(
        actual_window_words,
        vec![
            0xE92D_4000,
            0xE28F_E004,
            0xE59F_0008,
            0xE12F_FF10,
            0xE8BD_4000,
            0xE12F_FF1E,
            OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        ]
    );
}

fn owner_rom_no_bios_irq_handler_window_matches_staged_callback_thunk(machine: &GbaMachine) -> bool {
    let expected_window_words = [
        0xE92D_4000,
        0xE28F_E004,
        0xE59F_0008,
        0xE12F_FF10,
        0xE8BD_4000,
        0xE12F_FF1E,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
    ];

    expected_window_words
        .iter()
        .enumerate()
        .all(|(window_word_index, expected_window_word)| {
            read_word(machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + (window_word_index as u32 * 4)) == *expected_window_word
        })
}

fn step_machine_until_io_halfword_value_with_previous_and_current_instruction_addresses(
    machine: &mut GbaMachine,
    io_register_offset: u16,
    target_value: u16,
    max_instruction_count: usize,
) -> Option<(Option<u32>, Option<u32>)> {
    let mut previous_instruction_address = None;

    for _instruction_index in 0..max_instruction_count {
        let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();

        if read_io_halfword(machine, io_register_offset) == target_value {
            return Some((previous_instruction_address, current_instruction_address));
        }

        previous_instruction_address = current_instruction_address;
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();
    if read_io_halfword(machine, io_register_offset) == target_value {
        Some((previous_instruction_address, current_instruction_address))
    } else {
        None
    }
}

#[test]
fn owner_rom_startup_entry_callback_return_surface_is_unchanged_when_real_shared_loop_prepare_producer_bytes_are_present() {
    let mut baseline_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut producer_enabled_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_producer_and_callback_helpers();

    let baseline_reached_callback_return =
        step_machine_until_current_instruction_address(&mut baseline_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let producer_enabled_reached_callback_return =
        step_machine_until_current_instruction_address(&mut producer_enabled_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);

    assert!(baseline_reached_callback_return);
    assert!(producer_enabled_reached_callback_return);
    assert_eq!(
        baseline_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        producer_enabled_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &producer_enabled_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E25
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E25
    );
    assert_no_pending_dma(&baseline_machine);
    assert_no_pending_dma(&producer_enabled_machine);
}

#[test]
fn owner_rom_follow_on_startup_configures_runtime_tables_and_allocates_follow_on_state_before_hardware_setup() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_follow_on_startup_state(&mut machine);

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0080
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS), 0x03FF);
    for descriptor_address in [
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0030,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0044,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0058,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_006C,
    ] {
        assert_eq!(machine.memory_map.read_u8(descriptor_address).unwrap(), 0x0A);
        assert_eq!(machine.memory_map.read_u8(descriptor_address + 1).unwrap(), 0x02);
    }
    assert_eq!(
        read_word(&machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_hardware_setup_primes_runtime_flags_and_io_before_mode_branch_selection() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_hardware_setup_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_hardware_setup_startup_state(&mut machine);

    let reached_hardware_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_hardware_setup_block_end);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IE_OFFSET) & 0x0001, 0x0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS), 0x0008);
    assert_eq!(read_halfword(&machine, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS), 0x7FFF);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS), 0xFFFF_FFFF);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS), 0xFFFF);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 2), 0xFFFF);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & 0x08,
        0x08
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_non_mode_two_startup_branch_allocates_primary_state_and_reaches_shared_startup_loop() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_allocator_return_stub_to_rom_address(&mut rom_bytes, OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_hardware_setup_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_branch_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_hardware_setup_startup_state(&mut machine);

    let reached_shared_startup_loop_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0001);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(3).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_first_internal_cpu_set_zero_fill_is_the_boundary_that_clears_a_preseeded_no_bios_irq_handler_window() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_staged_no_bios_irq_handler();

    let reached_register_ram_reset_call =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 262_144);

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS)
    );
    assert!(reached_register_ram_reset_call.is_some());
    assert_owner_rom_no_bios_irq_handler_window_matches_staged_callback_thunk(&machine);

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2)
    );
    assert!(owner_rom_no_bios_irq_handler_window_matches_staged_callback_thunk(&machine));
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| {
                entry.instruction_address() == OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == "RegisterRamReset(flags=0xFC)"
            })
    );

    let reached_first_internal_cpu_set_call =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 262_144);

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert!(reached_first_internal_cpu_set_call.is_some());
    assert_owner_rom_no_bios_irq_handler_window_matches_staged_callback_thunk(&machine);

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2)
    );
    for window_word_index in 0..7usize {
        assert_eq!(
            read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + (window_word_index as u32 * 4)),
            0x0000_0000
        );
    }
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| {
                entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == "CpuSet(src=0x03007FDC,dst=0x03000000,ctrl=0x05001E00)"
            })
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_materializes_waitcnt_before_post_blank_save_completion_and_carries_it_into_the_first_shared_loop_entry() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0000);

    let waitcnt_materialization =
        step_machine_until_io_halfword_value_with_previous_and_current_instruction_addresses(&mut machine, GBA_IO_REGISTER_WAITCNT_OFFSET, 0x4014, 262_144);

    assert!(waitcnt_materialization.is_some());
    let (previous_instruction_address, current_instruction_address) = waitcnt_materialization.unwrap();
    let current_instruction_address = current_instruction_address.unwrap();

    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert!(previous_instruction_address.is_some());
    assert!(current_instruction_address < OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS);

    let reached_post_blank_save_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_post_blank_save_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);

    let reached_hardware_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_hardware_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);

    let reached_shared_startup_loop_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_no_pending_dma(&machine);
}

#[test]
fn isolated_shared_loop_entry_builder_matches_the_real_startup_entry_stack_surface_at_first_shared_loop_entry() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let isolated_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, false);

    let reached_shared_startup_loop_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        isolated_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    for register_index in [0usize, 1, 2, 3, ARM_STACK_POINTER_REGISTER_INDEX] {
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            isolated_shared_loop_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged from the real first shared-loop-entry surface"
        );
    }
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        read_word(&isolated_shared_loop_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS)
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        read_word(&isolated_shared_loop_entry_machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        isolated_shared_loop_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        read_word(
            &full_startup_entry_machine,
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
        ),
        read_word(
            &isolated_shared_loop_entry_machine,
            isolated_shared_loop_entry_machine
                .arm7tdmi_register_file()
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
        )
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&isolated_shared_loop_entry_machine);
}

#[test]
fn isolated_shared_loop_entry_builder_with_startup_waitstate_surface_matches_the_real_startup_entry_waitstate_surface_at_first_shared_loop_entry() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let isolated_shared_loop_entry_machine =
        build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers_and_startup_waitstate_surface(false, false, false, false);

    let reached_shared_startup_loop_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        isolated_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&isolated_shared_loop_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&isolated_shared_loop_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&isolated_shared_loop_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&isolated_shared_loop_entry_machine);
}

#[test]
fn loaded_program_entry_with_eeprom_media_reaches_first_shared_loop_entry_with_seeded_waitstate_and_runtime_slots_aligned() {
    let loaded_program_entry_machine =
        super::owner_rom_startup_path_real_entry_machine_builder::build_loaded_program_entry_owner_rom_machine_at_first_shared_loop_entry(true);
    let mut seeded_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    let seeded_startup_entry_reached_shared_loop_entry =
        step_machine_until_current_instruction_address(&mut seeded_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(seeded_startup_entry_reached_shared_loop_entry);
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        seeded_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    loaded_program_entry_machine
        .memory_map
        .with_io_register_bank(|register_bank: &GbaIoRegisterBank| {
            assert_eq!(register_bank.post_boot_flag(), 0x01);
            Ok(())
        })
        .unwrap();
    assert_eq!(read_io_halfword(&loaded_program_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(
        read_io_halfword(&loaded_program_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&seeded_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(read_io_halfword(&loaded_program_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(
        read_io_halfword(&loaded_program_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&seeded_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(read_io_halfword(&loaded_program_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(
        read_io_halfword(&loaded_program_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&seeded_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );
    assert_eq!(
        read_word(&loaded_program_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        read_word(&seeded_startup_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS)
    );
    assert_eq!(
        read_word(&loaded_program_entry_machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        read_word(&seeded_startup_entry_machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS)
    );
    assert_eq!(
        loaded_program_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        seeded_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap()
    );

    let eeprom_state = loaded_program_entry_machine
        .cartridge_hardware_state()
        .unwrap()
        .unwrap()
        .eeprom_state()
        .unwrap();
    assert_eq!(eeprom_state.command(), GbaCartridgeEepromCommandState::None);
    assert!(!eeprom_state.busy());
    assert_eq!(eeprom_state.storage_byte_count(), 0x0200);

    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&seeded_startup_entry_machine);
}

#[test]
fn loaded_program_entry_with_eeprom_media_isolates_the_remaining_stack_base_divergence_from_the_seeded_startup_entry_at_first_shared_loop_entry() {
    let loaded_program_entry_machine =
        super::owner_rom_startup_path_real_entry_machine_builder::build_loaded_program_entry_owner_rom_machine_at_first_shared_loop_entry(true);
    let mut seeded_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    let seeded_startup_entry_reached_shared_loop_entry =
        step_machine_until_current_instruction_address(&mut seeded_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(seeded_startup_entry_reached_shared_loop_entry);
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        seeded_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    for register_index in [
        0usize,
        1,
        2,
        3,
        4,
        5,
        6,
        7,
        8,
        9,
        10,
        11,
        12,
        ARM_LINK_REGISTER_INDEX,
    ] {
        assert_eq!(
            loaded_program_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            seeded_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged at the first shared-loop entry"
        );
    }

    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        seeded_startup_entry_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        "CPSR diverged at the first shared-loop entry"
    );
    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        seeded_startup_entry_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        "SPSR diverged at the first shared-loop entry"
    );

    let loaded_program_entry_stack_pointer = loaded_program_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let seeded_startup_entry_stack_pointer = seeded_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    assert_eq!(loaded_program_entry_stack_pointer, 0x0300_7EE0);
    assert_eq!(seeded_startup_entry_stack_pointer, 0x0300_7FDC);
    assert_eq!(
        seeded_startup_entry_stack_pointer.wrapping_sub(loaded_program_entry_stack_pointer),
        0x0000_00FC,
        "the remaining first shared-loop entry divergence should only be the startup stack base offset"
    );

    for stack_slot_offset in [-0x20i32, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00] {
        let loaded_program_entry_stack_slot_address = loaded_program_entry_stack_pointer.wrapping_add_signed(stack_slot_offset);
        let seeded_startup_entry_stack_slot_address = seeded_startup_entry_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&loaded_program_entry_machine, loaded_program_entry_stack_slot_address),
            read_word(&seeded_startup_entry_machine, seeded_startup_entry_stack_slot_address),
            "stack slot {stack_slot_offset:+#06X} diverged relative to the current stack pointer at the first shared-loop entry"
        );
    }

    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&seeded_startup_entry_machine);
}

#[test]
fn loaded_program_entry_with_eeprom_media_matches_a_restaged_real_startup_entry_surface_at_first_shared_loop_entry() {
    let loaded_program_entry_machine =
        super::owner_rom_startup_path_real_entry_machine_builder::build_loaded_program_entry_owner_rom_machine_at_first_shared_loop_entry(true);
    let mut restaged_real_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    let restaged_startup_entry_reached_shared_loop_entry =
        step_machine_until_current_instruction_address(&mut restaged_real_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(restaged_startup_entry_reached_shared_loop_entry);
    stage_owner_rom_startup_entry_real_first_shared_loop_entry_surface(&mut restaged_real_startup_entry_machine);

    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        restaged_real_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    for register_index in 0..16usize {
        assert_eq!(
            loaded_program_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            restaged_real_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged from the real first shared-loop-entry surface"
        );
    }

    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        restaged_real_startup_entry_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        "CPSR diverged from the real first shared-loop-entry surface"
    );
    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        restaged_real_startup_entry_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        "SPSR diverged from the real first shared-loop-entry surface"
    );

    let loaded_program_entry_stack_pointer = loaded_program_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let restaged_real_startup_entry_stack_pointer = restaged_real_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    assert_eq!(loaded_program_entry_stack_pointer, 0x0300_7EE0);
    assert_eq!(loaded_program_entry_stack_pointer, restaged_real_startup_entry_stack_pointer);

    for stack_slot_offset in [-0x20i32, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00] {
        let loaded_program_entry_stack_slot_address = loaded_program_entry_stack_pointer.wrapping_add_signed(stack_slot_offset);
        let restaged_real_startup_entry_stack_slot_address = restaged_real_startup_entry_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&loaded_program_entry_machine, loaded_program_entry_stack_slot_address),
            read_word(&restaged_real_startup_entry_machine, restaged_real_startup_entry_stack_slot_address),
            "stack slot {stack_slot_offset:+#06X} diverged from the real first shared-loop-entry surface"
        );
    }

    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&restaged_real_startup_entry_machine);
}

#[test]
fn owner_rom_startup_entry_has_already_dropped_to_the_shallower_stack_by_post_blank_save_completion_and_retains_it_through_follow_on_setup_completion() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    let reached_post_blank_save_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_post_blank_save_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_has_already_dropped_to_the_shallower_stack_by_follow_on_setup_completion_and_retains_it_through_first_shared_loop_entry() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );

    let reached_hardware_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_hardware_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );

    let reached_shared_startup_loop_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_has_already_dropped_to_the_shallower_stack_by_blank_save_return_and_retains_it_in_the_immediate_post_return_continuation() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    let reached_blank_save_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, 262_144);

    assert!(reached_blank_save_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_0080);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0046);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x0500_FCDE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0801_8B75);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_8C27
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 2)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_0800);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0046);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x0500_FCDE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0801_8B75);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_8C27
    );
    assert_no_pending_dma(&machine);
}
