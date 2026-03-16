use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::GbaMachine;
use super::machine_test_support::{GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, configure_dma_registers, write_halfword};

const POST_PPU_EDGE_CYCLE_COUNT: u32 = 3;

#[test]
fn hblank_irqs_rearm_a_pending_irq_delivery_delay_before_machine_step_returns() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::HBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0010)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::HBlank.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn hblank_irqs_consume_cycles_that_remain_after_the_phase_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::HBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0010)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine
        .step(GBA_PPU_HDRAW_CYCLE_COUNT + POST_PPU_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::HBlank.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn vblank_irqs_rearm_a_pending_irq_delivery_delay_before_machine_step_returns() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0008)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 0);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn vblank_irqs_consume_cycles_that_remain_after_the_scanline_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0008)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) + POST_PPU_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 0);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn vcounter_irqs_consume_cycles_that_remain_after_the_scanline_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VCounter.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0120)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine
        .step(GBA_PPU_SCANLINE_CYCLE_COUNT + POST_PPU_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn simultaneous_vblank_and_vcounter_irqs_consume_cycles_that_remain_after_the_scanline_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) + POST_PPU_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask()
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn hblank_dma_completion_irqs_rearm_a_pending_irq_delivery_delay_before_machine_step_returns() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0060, 0x4A4A);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0060, 0x0300_0060, 1, 0xE000);

    let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn hblank_dma_completion_irqs_consume_cycles_that_remain_after_the_trigger_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0060, 0x4A4A);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0060, 0x0300_0060, 1, 0xE000);

    let step_outcome = machine
        .step(GBA_PPU_HDRAW_CYCLE_COUNT + POST_PPU_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn vblank_dma_completion_irqs_rearm_a_pending_irq_delivery_delay_before_machine_step_returns() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0070, 0x5B5B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0070, 0x0300_0070, 1, 0xD000);

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn vblank_dma_completion_irqs_consume_cycles_that_remain_after_the_trigger_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0070, 0x5B5B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0070, 0x0300_0070, 1, 0xD000);

    let step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) + POST_PPU_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}
