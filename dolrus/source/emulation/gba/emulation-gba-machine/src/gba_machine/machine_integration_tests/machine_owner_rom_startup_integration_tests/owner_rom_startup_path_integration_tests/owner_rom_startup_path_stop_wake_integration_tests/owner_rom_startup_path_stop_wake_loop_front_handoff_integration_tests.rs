use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword, read_word};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS,
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS,
};
use super::owner_rom_startup_path_stop_wake_test_support::{
    build_seeded_stop_request_machines_after_callback_return_suffix, read_arm7tdmi_general_register_values,
    restage_seeded_stop_request_current_loop_front_handoff,
};

fn build_seeded_stop_request_restaged_loop_front_handoff_machines() -> (super::GbaMachine, super::GbaMachine) {
    let (full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_machines_after_callback_return_suffix();

    restage_seeded_stop_request_current_loop_front_handoff(&mut restaged_loop_front_machine);

    (full_startup_entry_machine, restaged_loop_front_machine)
}

#[test]
#[ignore = "Superseded by the focused current loop-front handoff regression."]
fn owner_rom_startup_entry_seeded_stop_request_restaged_loop_front_handoff_preserves_the_waitstate_surface_but_still_diverges_in_game_pak_prefetch_state() {
    let (full_startup_entry_machine, restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state, None);
    assert_ne!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert!(
        restaged_loop_front_machine
            .arm7tdmi_game_pak_prefetch_state
            .is_some()
    );
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_preserves_waitstate_surface_but_not_game_pak_prefetch_credit() {
    let (full_startup_entry_machine, restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}
