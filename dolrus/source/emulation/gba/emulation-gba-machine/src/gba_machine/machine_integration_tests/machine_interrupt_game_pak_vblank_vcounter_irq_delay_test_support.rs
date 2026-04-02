use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::GBA_PPU_SCANLINE_CYCLE_COUNT;

pub(super) const VBLANK_VCOUNTER_INTERRUPT_MASK: u16 = GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask();
pub(super) const VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK: u16 =
    GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask();

pub(super) fn configure_active_vblank_and_vcounter_irqs(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & VBLANK_VCOUNTER_INTERRUPT_MASK,
                VBLANK_VCOUNTER_INTERRUPT_MASK
            );
            Ok(())
        })
        .unwrap();
}
