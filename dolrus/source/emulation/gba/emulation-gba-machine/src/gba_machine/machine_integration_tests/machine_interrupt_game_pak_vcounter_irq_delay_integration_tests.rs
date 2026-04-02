use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::GBA_PPU_SCANLINE_CYCLE_COUNT;
use super::machine_interrupt_game_pak_cpu_competing_irq_delay_test_support::{
    assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared,
    assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared,
    assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared,
    assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time,
};
use super::machine_interrupt_game_pak_host_competing_irq_delay_test_support::{
    assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time,
};

fn configure_active_vcounter_irq(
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
                .write_display_status(register_bank, 0x0120)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::VCounter.bit_mask(),
                GbaInterruptKind::VCounter.bit_mask()
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_vcounter_request_is_cleared() {
    assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_vcounter_request_is_cleared() {
    assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn host_game_pak_irq_delay_survives_vcounter_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn host_game_pak_irq_delay_survives_vcounter_irq_service_until_the_vcounter_request_is_cleared() {
    assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(GbaInterruptKind::VCounter, configure_active_vcounter_irq);
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_vcounter_request_is_cleared() {
    assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_vcounter_request_is_cleared() {
    assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn cpu_game_pak_irq_delay_survives_vcounter_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn cpu_game_pak_irq_delay_survives_vcounter_irq_service_until_the_vcounter_request_is_cleared() {
    assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(GbaInterruptKind::VCounter, configure_active_vcounter_irq);
}
