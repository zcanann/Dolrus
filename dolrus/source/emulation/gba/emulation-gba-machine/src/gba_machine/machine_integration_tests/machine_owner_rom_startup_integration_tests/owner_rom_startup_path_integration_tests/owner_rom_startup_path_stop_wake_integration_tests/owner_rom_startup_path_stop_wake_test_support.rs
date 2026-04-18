use emulation_gba_io::GBA_IO_REGISTER_POSTFLG_OFFSET;

use super::super::super::machine_test_support::write_halfword;
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IME_HALFWORD_ADDRESS,
    OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS,
};
use super::super::owner_rom_startup_loop_test_support::{
    align_owner_rom_startup_entry_second_iteration_reentry_link_register,
    build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers_and_startup_waitstate_surface,
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface, stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface,
    stage_owner_rom_startup_entry_real_current_loop_front_register_and_stack_reentry_surface,
    stage_owner_rom_startup_entry_real_second_iteration_loop_front_reentry_surface, stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface,
};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;
use super::{
    GbaMachine, build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes,
    reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_and_live_loop_front_bytes,
};

pub(super) const OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS: u32 = 0x0801_9A66;

pub(super) fn seed_owner_rom_stop_request_state(machine: &mut GbaMachine) {
    const OWNER_ROM_MODE_TWO_INPUT_REPEAT_DELAY_STARTUP_VALUE: u8 = 0x0A;
    const OWNER_ROM_MODE_TWO_INPUT_REPEAT_INTERVAL_STARTUP_VALUE: u8 = 0x02;
    const OWNER_ROM_RUNTIME_OPTION_STARTUP_VALUE: u16 = 0x03FF;
    const OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_STARTUP_VALUE: u8 = 0x20;

    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    machine
        .memory_map
        .write_u8(
            OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS,
            OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_STARTUP_VALUE,
        )
        .unwrap();
    write_halfword(machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_OPTION_STARTUP_VALUE);
    write_halfword(machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    machine
        .memory_map
        .write_u8(
            OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS,
            OWNER_ROM_MODE_TWO_INPUT_REPEAT_DELAY_STARTUP_VALUE,
        )
        .unwrap();
    machine
        .memory_map
        .write_u8(
            OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS,
            OWNER_ROM_MODE_TWO_INPUT_REPEAT_INTERVAL_STARTUP_VALUE,
        )
        .unwrap();
    write_halfword(machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);
}

pub(super) fn read_arm7tdmi_general_register_values(machine: &GbaMachine) -> [u32; 16] {
    let mut general_register_values = [0; 16];
    for register_index in 0..16usize {
        general_register_values[register_index] = machine
            .arm7tdmi_register_file()
            .read_register(register_index)
            .unwrap();
    }

    general_register_values
}

fn seed_recent_hle_software_interrupt_history(
    source_machine: &GbaMachine,
    target_machine: &mut GbaMachine,
) {
    let recent_hle_software_interrupt_history = source_machine
        .arm7tdmi_execution_diagnostics
        .clone_recent_hle_software_interrupt_history();
    target_machine
        .arm7tdmi_execution_diagnostics
        .replace_recent_hle_software_interrupt_history(recent_hle_software_interrupt_history);
}

pub(super) fn build_seeded_stop_request_second_iteration_reentry_machines() -> (GbaMachine, GbaMachine) {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut staged_loop_front_machine =
        build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers_and_startup_waitstate_surface(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut staged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut staged_loop_front_machine);
    seed_recent_hle_software_interrupt_history(&full_startup_entry_machine, &mut staged_loop_front_machine);

    (full_startup_entry_machine, staged_loop_front_machine)
}

pub(super) fn build_loaded_program_entry_seeded_stop_request_real_second_iteration_reentry_machines(include_eeprom_media: bool) -> (GbaMachine, GbaMachine) {
    let mut loaded_program_entry_machine =
        super::owner_rom_startup_path_real_entry_machine_builder::build_loaded_program_entry_owner_rom_machine_at_first_shared_loop_entry(include_eeprom_media);
    let mut restaged_real_second_iteration_machine =
        build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers_and_startup_waitstate_surface(false, false, false, true);

    seed_owner_rom_stop_request_state(&mut loaded_program_entry_machine);
    seed_owner_rom_stop_request_state(&mut restaged_real_second_iteration_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut loaded_program_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    stage_owner_rom_startup_entry_real_second_iteration_loop_front_reentry_surface(&mut restaged_real_second_iteration_machine);
    restaged_real_second_iteration_machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();
    seed_recent_hle_software_interrupt_history(&loaded_program_entry_machine, &mut restaged_real_second_iteration_machine);

    (loaded_program_entry_machine, restaged_real_second_iteration_machine)
}

pub(super) fn align_seeded_stop_request_second_iteration_reentry_surface(machine: &mut GbaMachine) {
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(machine);
}

pub(super) fn step_seeded_stop_request_machines_to_callback_return_suffix_boundary(
    full_startup_entry_machine: &mut GbaMachine,
    staged_loop_front_machine: &mut GbaMachine,
) {
    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(staged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(staged_reached_callback_return_suffix);
}

pub(super) fn advance_seeded_stop_request_machines_past_callback_return_suffix(
    full_startup_entry_machine: &mut GbaMachine,
    staged_loop_front_machine: &mut GbaMachine,
) {
    step_seeded_stop_request_machines_to_callback_return_suffix_boundary(full_startup_entry_machine, staged_loop_front_machine);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        staged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }
}

pub(super) fn build_seeded_stop_request_machines_after_callback_return_suffix() -> (GbaMachine, GbaMachine) {
    let (mut full_startup_entry_machine, mut staged_loop_front_machine) = build_seeded_stop_request_second_iteration_reentry_machines();

    align_seeded_stop_request_second_iteration_reentry_surface(&mut staged_loop_front_machine);
    advance_seeded_stop_request_machines_past_callback_return_suffix(&mut full_startup_entry_machine, &mut staged_loop_front_machine);
    reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_and_live_loop_front_bytes(&mut full_startup_entry_machine);

    (full_startup_entry_machine, staged_loop_front_machine)
}

pub(super) fn restage_seeded_stop_request_current_loop_front_handoff(machine: &mut GbaMachine) {
    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(machine);
}

pub(super) fn restage_seeded_stop_request_real_current_loop_front_handoff(machine: &mut GbaMachine) {
    stage_owner_rom_startup_entry_real_current_loop_front_register_and_stack_reentry_surface(machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(machine);
}

pub(super) fn restage_seeded_stop_request_real_current_loop_front_exact_state_handoff(
    source_machine: &GbaMachine,
    target_machine: &mut GbaMachine,
) {
    let source_register_file = source_machine.arm7tdmi_register_file().clone();
    target_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            *register_file = source_register_file;
            Ok(())
        })
        .unwrap();
}
