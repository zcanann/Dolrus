use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::machine_test_support::{assert_no_pending_dma, read_io_halfword};
use super::owner_rom_startup_path_stop_wake_resume_test_support::{
    assert_seeded_stop_request_machine_surfaces_match, build_seeded_stop_request_restaged_loop_front_handoff_machines,
};

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_preserves_waitstate_surface_and_clears_stale_game_pak_prefetch_credit() {
    let (full_startup_entry_machine, restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after restaging the current loop-front handoff",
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
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}
