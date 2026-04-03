use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};
use emulation_gba_timers::GbaTimerId;

use super::super::machine_system_control_test_support::{
    CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES, arm_serial_joybus_receive_interrupt, clear_interrupt_request,
};
use super::machine_halt_same_step_irq_rearm_test_support::{
    assert_halt_request_enters_low_power, assert_irq_entry_after_rearmed_delay, assert_pending_game_pak_delay, assert_pending_serial_delay,
    assert_rearmed_halt_irq_state, build_same_step_irq_rearm_machine,
};

#[test]
fn halted_machine_rearms_with_a_timer1_irq_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_a_timer1_overflow_arrives_in_the_same_step() {
    let mut machine = build_same_step_irq_rearm_machine();

    assert_halt_request_enters_low_power(&mut machine);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::Timer1.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x00C0)
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    assert_pending_game_pak_delay(&mut machine);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let timer_rearm_step_outcome = machine.step(4).unwrap();

    assert_eq!(timer_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_rearmed_halt_irq_state(&machine, GbaInterruptKind::Timer1.bit_mask());

    assert_irq_entry_after_rearmed_delay(&mut machine);
}

#[test]
fn halted_machine_rearms_with_a_timer1_irq_when_a_pending_serial_irq_is_cleared_before_a_timer1_overflow_arrives_in_the_same_step() {
    let mut machine = build_same_step_irq_rearm_machine();

    assert_halt_request_enters_low_power(&mut machine);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::Timer1.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x00C0)
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    assert_pending_serial_delay(&mut machine);

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let timer_rearm_step_outcome = machine.step(4).unwrap();

    assert_eq!(timer_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_rearmed_halt_irq_state(&machine, GbaInterruptKind::Timer1.bit_mask());

    assert_irq_entry_after_rearmed_delay(&mut machine);
}
