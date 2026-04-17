use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword};
use super::super::owner_rom_startup_addresses::{OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;
use super::owner_rom_startup_path_stop_wake_test_support::{
    OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS, build_seeded_stop_request_machines_after_callback_return_suffix,
    read_arm7tdmi_general_register_values, restage_seeded_stop_request_current_loop_front_handoff,
};

fn build_seeded_stop_request_restaged_loop_front_handoff_machines() -> (super::GbaMachine, super::GbaMachine) {
    let (full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_machines_after_callback_return_suffix();

    restage_seeded_stop_request_current_loop_front_handoff(&mut restaged_loop_front_machine);

    (full_startup_entry_machine, restaged_loop_front_machine)
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_reaches_prefetch_timing_alignment_at_0x08019a66_and_both_paths_reach_the_real_stop_boundary_once_real_flag_service_bytes_stay_live()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for _instruction_index in 0..4usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );
    assert_eq!(
        restaged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );

    let full_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);
    let restaged_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);

    assert!(full_reached_stop_boundary);
    assert!(restaged_reached_stop_boundary);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        restaged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(restaged_loop_front_machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS)
    );
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0000);
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}
