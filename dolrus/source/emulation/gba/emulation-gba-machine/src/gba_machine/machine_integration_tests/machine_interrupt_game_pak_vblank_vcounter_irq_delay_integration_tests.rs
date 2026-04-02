use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::{GBA_IO_START_ADDRESS, GBA_PPU_SCANLINE_CYCLE_COUNT, initialize_arm7tdmi_instruction_execution, write_word};
use super::machine_interrupt_game_pak_test_support::{
    GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, provision_e_reader_test_cartridge, step_until_irq_is_serviced,
};

const VBLANK_VCOUNTER_INTERRUPT_MASK: u16 = GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask();
const VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK: u16 =
    GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask();

fn configure_active_vblank_and_vcounter_irqs(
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

#[test]
fn host_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, VBLANK_VCOUNTER_INTERRUPT_MASK);
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VBlank.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VCounter.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared() {
    let program_instruction_address = 0x0200_0570;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, VBLANK_VCOUNTER_INTERRUPT_MASK);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VBlank.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VCounter.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, VBLANK_VCOUNTER_INTERRUPT_MASK);
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VBlank.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VCounter.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared() {
    let program_instruction_address = 0x0200_0670;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, VBLANK_VCOUNTER_INTERRUPT_MASK);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VBlank.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::VCounter.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}
