use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialTransferCompletion};

use crate::GbaMachine;

use super::POST_EVENT_EDGE_CYCLE_COUNT;

const JOYBUS_TRANSFER_TRANSMIT_DATA: u32 = 0x1122_3344;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum JoybusInterruptCommand {
    Reset,
    Receive,
    Transfer,
}

fn configure_joybus_interrupt_command(
    machine: &mut GbaMachine,
    joybus_interrupt_command: JoybusInterruptCommand,
) {
    machine.write_serial_mode_control(0xC000).unwrap();
    assert_eq!(machine.write_serial_joybus_control(0x0040).unwrap(), 0x0040);

    match joybus_interrupt_command {
        JoybusInterruptCommand::Reset => {
            assert_eq!(machine.write_serial_joybus_status(0x0030).unwrap(), 0x0030);
        }
        JoybusInterruptCommand::Receive => {}
        JoybusInterruptCommand::Transfer => {
            assert_eq!(machine.write_serial_joybus_status(0x0030).unwrap(), 0x0030);
            assert_eq!(
                machine
                    .write_serial_joybus_transmit_data(JOYBUS_TRANSFER_TRANSMIT_DATA)
                    .unwrap(),
                JOYBUS_TRANSFER_TRANSMIT_DATA
            );
        }
    }
}

fn execute_joybus_interrupt_command(
    machine: &mut GbaMachine,
    joybus_interrupt_command: JoybusInterruptCommand,
) -> bool {
    let command_outcome = match joybus_interrupt_command {
        JoybusInterruptCommand::Reset => machine
            .execute_serial_joybus_command(GbaSerialJoybusCommand::Reset)
            .unwrap(),
        JoybusInterruptCommand::Receive => machine
            .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
            .unwrap(),
        JoybusInterruptCommand::Transfer => machine
            .execute_serial_joybus_command(GbaSerialJoybusCommand::Transfer)
            .unwrap(),
    };

    command_outcome.interrupt_requested()
}

#[test]
fn normal_8_serial_completion_requests_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;
    assert!(machine.advance_serial_transfer_cycles(64));

    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal8 { received_value: 0x12 }, None)
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn serial_completion_requests_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;
    assert!(machine.advance_serial_transfer_cycles(256));

    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 }, None,)
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn multiplayer_serial_completion_requests_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_multiplayer_send_data(0x5566).unwrap();
    machine.write_serial_control(0x6080).unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;
    assert!(machine.advance_serial_transfer_cycles(31_976));

    assert!(
        machine
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0x4444],
                },
                None,
            )
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn joybus_serial_commands_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    for joybus_interrupt_command in [
        JoybusInterruptCommand::Reset,
        JoybusInterruptCommand::Receive,
        JoybusInterruptCommand::Transfer,
    ] {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
                Ok(())
            })
            .unwrap();
        configure_joybus_interrupt_command(&mut machine, joybus_interrupt_command);
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

        assert!(execute_joybus_interrupt_command(&mut machine, joybus_interrupt_command));

        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
        machine
            .memory_map
            .with_io_register_bank(|register_bank| {
                assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
                Ok(())
            })
            .unwrap();
    }
}

#[test]
fn normal_8_serial_completion_irqs_can_consume_cycles_that_remain_after_a_local_transfer_reaches_ready_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_8_data(0x7A).unwrap(), 0x7A);
    machine.write_serial_control(0x4082).unwrap();

    let step_outcome = machine.step(64 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert!(step_outcome.serial_step_outcome().transfer_ready_to_finish());
    assert_eq!(
        step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(POST_EVENT_EDGE_CYCLE_COUNT)
    );
    assert!(
        machine
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Normal8 { received_value: 0x12 },
                step_outcome
                    .serial_step_outcome()
                    .transfer_ready_post_event_cycle_count(),
            )
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn serial_completion_irqs_can_consume_cycles_that_remain_after_a_local_transfer_reaches_ready_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);

    let step_outcome = machine.step(256 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert!(step_outcome.serial_step_outcome().transfer_ready_to_finish());
    assert_eq!(
        step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(POST_EVENT_EDGE_CYCLE_COUNT)
    );
    assert!(
        machine
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 },
                step_outcome
                    .serial_step_outcome()
                    .transfer_ready_post_event_cycle_count(),
            )
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn multiplayer_serial_completion_irqs_can_consume_cycles_that_remain_after_link_completion() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_multiplayer_send_data(0x5566).unwrap();
    machine.write_serial_control(0x6080).unwrap();
    assert!(machine.advance_serial_transfer_cycles(31_976));

    assert!(
        machine
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0x4444],
                },
                Some(POST_EVENT_EDGE_CYCLE_COUNT),
            )
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}
