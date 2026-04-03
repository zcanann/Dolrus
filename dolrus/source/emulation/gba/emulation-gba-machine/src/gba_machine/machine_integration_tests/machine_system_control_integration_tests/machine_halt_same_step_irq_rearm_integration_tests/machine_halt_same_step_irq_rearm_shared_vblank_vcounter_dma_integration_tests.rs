use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::super::machine_test_support::{GBA_PPU_SCANLINE_CYCLE_COUNT, configure_dma_registers, write_halfword};
use super::super::machine_system_control_test_support::{
    CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES, arm_serial_joybus_receive_interrupt, clear_interrupt_request,
};
use super::machine_halt_same_step_irq_rearm_test_support::{
    SAME_STEP_PPU_POST_EDGE_CYCLE_COUNT, assert_halt_request_enters_low_power, assert_irq_entry_after_rearmed_delay, assert_pending_game_pak_delay,
    assert_pending_serial_delay, assert_rearmed_halt_irq_state, build_same_step_irq_rearm_machine,
};

#[test]
fn halted_machine_rearms_with_simultaneous_vblank_vcounter_and_vblank_dma_completion_irqs_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_the_shared_scanline_edge_arrives_in_the_same_step()
 {
    let mut machine = build_same_step_irq_rearm_machine();

    assert_halt_request_enters_low_power(&mut machine);

    write_halfword(&mut machine, 0x0200_0080, 0x6C6C);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask()
                    | GbaInterruptKind::VBlank.bit_mask()
                    | GbaInterruptKind::VCounter.bit_mask()
                    | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0080, 0x0300_0080, 1, 0xD000);
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    assert_pending_game_pak_delay(&mut machine);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let simultaneous_vblank_dma_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + SAME_STEP_PPU_POST_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_rearmed_halt_irq_state(
        &machine,
        GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
    );

    assert_irq_entry_after_rearmed_delay(&mut machine);
}

#[test]
fn halted_machine_rearms_with_simultaneous_vblank_vcounter_and_vblank_dma_completion_irqs_when_a_pending_serial_irq_is_cleared_before_the_shared_scanline_edge_arrives_in_the_same_step()
 {
    let mut machine = build_same_step_irq_rearm_machine();

    assert_halt_request_enters_low_power(&mut machine);

    write_halfword(&mut machine, 0x0200_0090, 0x7D7D);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask()
                    | GbaInterruptKind::VBlank.bit_mask()
                    | GbaInterruptKind::VCounter.bit_mask()
                    | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0090, 0x0300_0090, 1, 0xD000);
    arm_serial_joybus_receive_interrupt(&mut machine);

    assert_pending_serial_delay(&mut machine);

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let simultaneous_vblank_dma_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + SAME_STEP_PPU_POST_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_rearmed_halt_irq_state(
        &machine,
        GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
    );

    assert_irq_entry_after_rearmed_delay(&mut machine);
}
