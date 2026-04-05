use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET};
use emulation_gba_timers::GbaTimerId;

use super::super::machine_test_support::GBA_IO_START_ADDRESS;
use super::POST_EVENT_EDGE_CYCLE_COUNT;
use crate::GbaMachine;

#[test]
fn cpu_if_writes_do_not_arm_a_pending_irq_delivery_delay_until_ime_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x00C1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    let step_outcome = machine.step(64 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert_eq!(
        step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        1
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
}

#[test]
fn cpu_ime_writes_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
}

#[test]
fn cpu_if_writes_cancel_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(2);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_key_control_writes_rearm_a_pending_keypad_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    assert!(!machine.press_key(GbaKey::A).unwrap());
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x4000 | u32::from(GbaKey::A.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
            Ok(())
        })
        .unwrap();
}
