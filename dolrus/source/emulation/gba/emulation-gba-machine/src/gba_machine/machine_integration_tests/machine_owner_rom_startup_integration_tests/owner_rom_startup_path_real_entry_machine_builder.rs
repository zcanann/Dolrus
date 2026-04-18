use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS,
};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;
use crate::GbaMachine;

pub(super) fn build_loaded_program_entry_owner_rom_machine_at_first_shared_loop_entry(include_eeprom_media: bool) -> GbaMachine {
    let mut machine = super::build_loaded_program_entry_owner_rom_machine_with_real_shared_loop_helpers_and_seeded_hardware_setup_state(include_eeprom_media);

    let reached_shared_loop_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_loop_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    machine
}

pub(super) fn build_loaded_program_entry_owner_rom_machine_at_second_iteration_reentry_fallthrough(include_eeprom_media: bool) -> GbaMachine {
    const OWNER_ROM_CALLBACK_RETURN_SUFFIX_INSTRUCTION_COUNT: usize = 3;

    let mut machine = build_loaded_program_entry_owner_rom_machine_at_first_shared_loop_entry(include_eeprom_media);
    let reached_callback_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);

    assert!(reached_callback_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );

    for _suffix_instruction_index in 0..OWNER_ROM_CALLBACK_RETURN_SUFFIX_INSTRUCTION_COUNT {
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    machine
}
