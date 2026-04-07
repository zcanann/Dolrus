use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET,
    GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET,
    GBA_IO_REGISTER_SIOMULTI0_OFFSET, GBA_IO_REGISTER_SIOMULTI1_OFFSET, GBA_IO_REGISTER_SIOMULTI2_OFFSET, GBA_IO_REGISTER_SIOMULTI3_OFFSET, GbaIoRegisterBank,
};

use crate::{
    GbaSerialControl, GbaSerialController, GbaSerialJoybusCommand, GbaSerialMode, GbaSerialMultiplayerBaudRate, GbaSerialTransferCompletion,
    GbaSerialTransferRequest, GbaSerialUnsupportedActivity,
};

#[test]
fn decodes_serial_modes_from_siocnt_and_rcnt() {
    assert_eq!(GbaSerialMode::from_control_registers(0x0000, 0x0000), GbaSerialMode::Normal8);
    assert_eq!(GbaSerialMode::from_control_registers(0x1000, 0x0000), GbaSerialMode::Normal32);
    assert_eq!(GbaSerialMode::from_control_registers(0x2000, 0x0000), GbaSerialMode::Multiplayer);
    assert_eq!(GbaSerialMode::from_control_registers(0x3000, 0x0000), GbaSerialMode::Uart);
    assert_eq!(GbaSerialMode::from_control_registers(0x0000, 0x8000), GbaSerialMode::Gpio);
    assert_eq!(GbaSerialMode::from_control_registers(0x0000, 0xC000), GbaSerialMode::JoyBus);
}

#[test]
fn decodes_multiplayer_control_bits_and_baud_rate_cycles() {
    let serial_control = GbaSerialControl::new(0x60FE);

    assert!(serial_control.irq_enabled());
    assert_eq!(serial_control.multiplayer_baud_rate(), GbaSerialMultiplayerBaudRate::Baud57600);
    assert!(serial_control.multiplayer_busy());
    assert_eq!(
        serial_control
            .multiplayer_baud_rate()
            .transfer_cycles_for_connected_device_count(2)
            .unwrap(),
        16_241
    );
}

#[test]
fn writes_rcnt_with_gpio_and_non_gpio_rules() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();

    let gpio_mode_control = serial_controller
        .write_mode_control(&mut register_bank, 0x81FF)
        .unwrap();
    let normal_mode_control = serial_controller
        .write_mode_control(&mut register_bank, 0x01F0)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(gpio_mode_control, 0x81FF);
    assert_eq!(normal_mode_control, 0x01FF);
    assert_eq!(serial_port_state.mode(), GbaSerialMode::Normal8);
}

#[test]
fn gpio_mode_control_writes_mark_unsupported_activity_pending() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();

    serial_controller
        .write_mode_control(&mut register_bank, 0x81FF)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Gpio);
    assert!(serial_port_state.gpio_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Gpio));
}

#[test]
fn writes_multiplayer_serial_control_and_updates_rcnt_lines() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller.set_multiplayer_device_id(&mut register_bank, 2);
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    assert_eq!(
        serial_controller
            .write_multiplayer_send_data(&mut register_bank, 0xABCD)
            .unwrap(),
        0xABCD
    );

    let stored_serial_control = serial_controller
        .write_serial_control(&mut register_bank, 0x2000)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(stored_serial_control, 0x202C);
    assert_eq!(register_bank.serial_control(), 0x202C);
    assert_eq!(register_bank.mode_control(), 0x0005);
    assert_eq!(serial_port_state.mode(), GbaSerialMode::Multiplayer);
    assert_eq!(serial_port_state.multiplayer_device_id(), 2);
    assert_eq!(serial_port_state.connected_device_count(), 2);
    assert!(serial_port_state.multiplayer_ready());
    assert_eq!(serial_port_state.multiplayer_send_data(), 0xABCD);
    assert!(!serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), None);
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(94_884));
}

#[test]
fn uart_payload_writes_mark_unsupported_activity_pending() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();

    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x3000)
        .unwrap();
    serial_controller
        .write_normal_8_data(&mut register_bank, 0x7A)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Uart);
    assert_eq!(serial_port_state.normal_8_data(), 0x7A);
    assert!(serial_port_state.uart_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Uart));
}

#[test]
fn writes_joybus_registers_with_mgba_compatible_masking_rules() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET), 0x0047)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), 0x003A)
        .unwrap();

    let stored_joybus_control = serial_controller
        .write_joybus_control(&mut register_bank, 0x0003)
        .unwrap();
    let stored_joybus_status = serial_controller
        .write_joybus_status(&mut register_bank, 0x0010)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(stored_joybus_control, 0x0004);
    assert_eq!(stored_joybus_status, 0x001A);
    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_control(), 0x0004);
    assert_eq!(serial_port_state.joybus_status(), 0x001A);
}

#[test]
fn joybus_transmit_writes_mark_unsupported_activity_pending() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();

    assert_eq!(
        serial_controller
            .write_joybus_transmit_data(&mut register_bank, 0x1122_3344)
            .unwrap(),
        0x1122_3344
    );
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(serial_port_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(serial_port_state.joybus_status(), 0x0008);
    assert_eq!(serial_port_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(serial_port_state.joybus_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::JoyBus));
}

#[test]
fn joybus_poll_and_reset_commands_return_mgba_compatible_status_packets() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    serial_controller
        .write_joybus_control(&mut register_bank, 0x0040)
        .unwrap();
    serial_controller
        .write_joybus_status(&mut register_bank, 0x0030)
        .unwrap();

    let poll_outcome = serial_controller
        .execute_joybus_command(&mut register_bank, GbaSerialJoybusCommand::Poll)
        .unwrap();
    let reset_outcome = serial_controller
        .execute_joybus_command(&mut register_bank, GbaSerialJoybusCommand::Reset)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(poll_outcome.response_len(), 3);
    assert_eq!(poll_outcome.response_bytes(), &[0x00, 0x04, 0x30]);
    assert!(!poll_outcome.interrupt_requested());
    assert_eq!(reset_outcome.response_len(), 3);
    assert_eq!(reset_outcome.response_bytes(), &[0x00, 0x04, 0x30]);
    assert!(reset_outcome.interrupt_requested());
    assert_eq!(serial_port_state.joybus_control(), 0x0041);
    assert_eq!(serial_port_state.joybus_status(), 0x0030);
    assert_eq!(serial_port_state.pending_joybus_host_command(), None);
    assert!(!serial_port_state.joybus_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), None);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
}

#[test]
fn joybus_receive_commands_store_data_and_raise_the_receive_status_bits() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    serial_controller
        .write_joybus_control(&mut register_bank, 0x0040)
        .unwrap();

    let receive_outcome = serial_controller
        .execute_joybus_command(&mut register_bank, GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(receive_outcome.response_len(), 1);
    assert_eq!(receive_outcome.response_bytes(), &[0x02]);
    assert!(receive_outcome.interrupt_requested());
    assert_eq!(serial_port_state.joybus_control(), 0x0042);
    assert_eq!(serial_port_state.joybus_status(), 0x0002);
    assert_eq!(serial_port_state.joybus_receive_data(), 0x1122_3344);
    assert_eq!(serial_port_state.pending_joybus_host_command(), None);
    assert!(!serial_port_state.joybus_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), None);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
}

#[test]
fn joybus_transfer_commands_return_the_pending_payload_and_clear_the_transmit_status_bit() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    serial_controller
        .write_joybus_control(&mut register_bank, 0x0040)
        .unwrap();
    serial_controller
        .write_joybus_status(&mut register_bank, 0x0030)
        .unwrap();
    serial_controller
        .write_joybus_transmit_data(&mut register_bank, 0x1122_3344)
        .unwrap();

    let transfer_outcome = serial_controller
        .execute_joybus_command(&mut register_bank, GbaSerialJoybusCommand::Transfer)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(transfer_outcome.response_len(), 5);
    assert_eq!(transfer_outcome.response_bytes(), &[0x44, 0x33, 0x22, 0x11, 0x38]);
    assert!(transfer_outcome.interrupt_requested());
    assert_eq!(serial_port_state.joybus_control(), 0x0044);
    assert_eq!(serial_port_state.joybus_status(), 0x0030);
    assert_eq!(serial_port_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(serial_port_state.pending_joybus_host_command(), None);
    assert!(!serial_port_state.joybus_activity_pending());
    assert_eq!(serial_port_state.unsupported_activity(), None);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
}

#[test]
fn routed_serial_mmio_writes_preserve_unhandled_joybus_receive_registers() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0xC000)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET), 0xABCD)
        .unwrap();

    let stored_value = serial_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, 0x1122)
        .unwrap();

    assert_eq!(stored_value, 0xABCD);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET), 0xABCD);
}

#[test]
fn routed_serial_mmio_writes_still_raise_transfer_pending_when_gpio_mode_does_not_handle_joybus_payloads() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET), 0xCAFE)
        .unwrap();

    let stored_value = serial_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, 0x1122)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(stored_value, 0xCAFE);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET), 0xCAFE);
    assert_eq!(serial_port_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(serial_port_state.joybus_status(), 0x0008);
    assert_eq!(serial_port_state.pending_joybus_host_command(), None);
    assert_eq!(serial_port_state.unsupported_activity(), None);
}

#[test]
fn session_owned_multiplayer_readiness_can_clear_and_restore_the_ready_bit() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller.set_multiplayer_device_id(&mut register_bank, 1);
    serial_controller
        .set_connected_device_count(&mut register_bank, 1)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2000)
        .unwrap();

    serial_controller.set_multiplayer_ready(&mut register_bank, false);
    let not_ready_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(register_bank.serial_control(), 0x2014);
    assert!(!not_ready_state.multiplayer_ready());

    serial_controller.set_multiplayer_ready(&mut register_bank, true);
    let ready_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(register_bank.serial_control(), 0x201C);
    assert!(ready_state.multiplayer_ready());
}

#[test]
fn starts_multiplayer_transfers_for_master_writes() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();

    let stored_serial_control = serial_controller
        .write_serial_control(&mut register_bank, 0x2080)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(stored_serial_control, 0x208C);
    assert_eq!(register_bank.mode_control(), 0x0000);
    assert!(serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), Some(31_976));
    assert!(!serial_port_state.transfer_ready_to_finish());
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF);
}

#[test]
fn reports_typed_active_transfer_requests_for_master_multiplayer_transfers() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    serial_controller
        .write_multiplayer_send_data(&mut register_bank, 0xCAFE)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2082)
        .unwrap();

    let active_transfer = serial_controller
        .active_transfer(&register_bank)
        .unwrap()
        .unwrap();

    assert_eq!(
        active_transfer,
        GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 0,
            send_data: 0xCAFE,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        }
    );
    assert!(!active_transfer.ready_to_finish());
}

#[test]
fn starts_secondary_multiplayer_transfers_for_raw_busy_writes() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller.set_multiplayer_device_id(&mut register_bank, 2);
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444)
        .unwrap();
    serial_controller
        .write_multiplayer_send_data(&mut register_bank, 0xCAFE)
        .unwrap();

    let stored_serial_control = serial_controller
        .write_serial_control(&mut register_bank, 0x2082)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(stored_serial_control, 0x20AE);
    assert_eq!(register_bank.mode_control(), 0x0004);
    assert_eq!(serial_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
    assert!(serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), Some(16_241));
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 2,
            send_data: 0xCAFE,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF);
}

#[test]
fn activates_secondary_multiplayer_transfers_without_rewriting_raw_serial_control_bits() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller.set_multiplayer_device_id(&mut register_bank, 2);
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    serial_controller
        .write_multiplayer_send_data(&mut register_bank, 0xCAFE)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2002)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444)
        .unwrap();

    serial_controller
        .activate_secondary_multiplayer_transfer(&mut register_bank)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(register_bank.serial_control(), 0x20AE);
    assert_eq!(register_bank.mode_control(), 0x0004);
    assert_eq!(serial_port_state.multiplayer_device_id(), 2);
    assert_eq!(serial_port_state.connected_device_count(), 2);
    assert!(serial_port_state.multiplayer_ready());
    assert_eq!(serial_port_state.multiplayer_send_data(), 0xCAFE);
    assert_eq!(serial_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
    assert!(serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), Some(16_241));
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF);
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 2,
            send_data: 0xCAFE,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
}

#[test]
fn activates_secondary_multiplayer_transfers_with_raw_start_side_effects() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller.set_multiplayer_device_id(&mut register_bank, 2);
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    serial_controller
        .write_multiplayer_send_data(&mut register_bank, 0xCAFE)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2000)
        .unwrap();
    register_bank.set_serial_control_register_value(0x2002);
    register_bank.set_mode_control_register_value(0x0000);
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444)
        .unwrap();

    serial_controller
        .activate_secondary_multiplayer_transfer(&mut register_bank)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(register_bank.serial_control(), 0x20AE);
    assert_eq!(register_bank.mode_control(), 0x0004);
    assert_eq!(serial_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(16_241));
    assert_eq!(serial_port_state.configured_transfer_cycle_count(), Some(16_241));
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 2,
            send_data: 0xCAFE,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
}

#[test]
fn activates_secondary_multiplayer_transfers_with_explicit_cycle_count_overrides_local_timing() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller.set_multiplayer_device_id(&mut register_bank, 2);
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    serial_controller
        .write_multiplayer_send_data(&mut register_bank, 0xCAFE)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2000)
        .unwrap();
    register_bank.set_serial_control_register_value(0x2002);
    register_bank.set_mode_control_register_value(0x0000);
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333)
        .unwrap();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444)
        .unwrap();

    serial_controller
        .activate_secondary_multiplayer_transfer_with_cycle_count(&mut register_bank, 5_755)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(register_bank.serial_control(), 0x20AE);
    assert_eq!(register_bank.mode_control(), 0x0004);
    assert_eq!(serial_port_state.multiplayer_receive_data(), [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]);
    assert_eq!(serial_port_state.configured_transfer_cycle_count(), Some(16_241));
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(5_755));
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 2,
            send_data: 0xCAFE,
            remaining_cycle_count: 5_755,
            total_cycle_count: 5_755,
        })
    );
}

#[test]
fn finishes_multiplayer_transfers_and_requests_serial_interrupts() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_multiplayer_send_data(&mut register_bank, 0xABCD)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x6080)
        .unwrap();
    assert!(serial_controller.advance_transfer_cycles(31_976));

    let interrupt_requested = serial_controller
        .finish_transfer(
            &mut register_bank,
            GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0x4444],
            },
        )
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(interrupt_requested);
    assert_eq!(register_bank.serial_control(), 0x600C);
    assert_eq!(register_bank.mode_control(), 0x0001);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET), 0xABCD);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444);
    assert_eq!(serial_port_state.multiplayer_send_data(), 0xABCD);
    assert_eq!(serial_port_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0x4444]);
    assert!(!serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), None);
}

#[test]
fn generic_transfer_completion_rejects_mismatched_transfer_modes() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2080)
        .unwrap();

    let mismatch_error = serial_controller
        .finish_transfer(&mut register_bank, GbaSerialTransferCompletion::Normal8 { received_value: 0x12 })
        .unwrap_err();

    assert_eq!(
        mismatch_error.message(),
        "gba serial transfer completion mode Normal8 does not match active transfer mode Multiplayer"
    );
}

#[test]
fn rejects_transfer_completion_before_the_transfer_is_ready() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2080)
        .unwrap();

    let completion_error = serial_controller
        .finish_transfer(
            &mut register_bank,
            GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0x4444],
            },
        )
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba serial transfer completion for Multiplayer was requested 31976 cycles before the transfer became ready"
    );
}

#[test]
fn writes_normal_8_payloads_and_reports_them_in_port_state() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();

    assert_eq!(
        serial_controller
            .write_normal_8_data(&mut register_bank, 0x7A)
            .unwrap(),
        0x7A
    );
    serial_controller
        .write_serial_control(&mut register_bank, 0x0000)
        .unwrap();

    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(serial_port_state.mode(), GbaSerialMode::Normal8);
    assert_eq!(serial_port_state.normal_8_data(), 0x7A);
    assert!(!serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), None);
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(512));
}

#[test]
fn finishes_normal_32_transfers_and_requests_serial_interrupts() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    assert_eq!(
        serial_controller
            .write_normal_32_data(&mut register_bank, 0x5566_7788)
            .unwrap(),
        0x5566_7788
    );
    serial_controller
        .write_serial_control(&mut register_bank, 0x5082)
        .unwrap();
    assert!(serial_controller.advance_transfer_cycles(256));

    let interrupt_requested = serial_controller
        .finish_transfer(&mut register_bank, GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 })
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(interrupt_requested);
    assert_eq!(register_bank.serial_control(), 0x5006);
    assert_eq!(serial_port_state.transfer_cycle_count(), Some(256));
    assert_eq!(serial_port_state.normal_32_data(), 0x1122_3344);
    assert!(!serial_port_state.transfer_in_progress());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), None);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIODATA32_LO_OFFSET), 0x3344);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIODATA32_HI_OFFSET), 0x1122);
}

#[test]
fn generic_transfer_completion_finishes_normal_8_transfers() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_8_data(&mut register_bank, 0x7A)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x4082)
        .unwrap();

    let active_transfer = serial_controller
        .active_transfer(&register_bank)
        .unwrap()
        .unwrap();

    assert_eq!(
        active_transfer,
        GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        }
    );
    assert!(serial_controller.advance_transfer_cycles(64));
    assert!(
        serial_controller
            .finish_transfer(&mut register_bank, GbaSerialTransferCompletion::Normal8 { received_value: 0xBC },)
            .unwrap()
    );

    let completed_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(completed_state.normal_8_data(), 0xBC);
    assert_eq!(completed_state.active_transfer(), None);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
}

#[test]
fn advances_multiplayer_transfer_progress_until_the_transfer_is_ready_to_finish() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2082)
        .unwrap();

    assert!(!serial_controller.advance_transfer_cycles(8_000));
    let in_progress_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(in_progress_state.transfer_in_progress());
    assert_eq!(in_progress_state.remaining_transfer_cycle_count(), Some(8_241));
    assert!(!in_progress_state.transfer_ready_to_finish());

    assert!(serial_controller.advance_transfer_cycles(8_241));
    let ready_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(ready_state.transfer_in_progress());
    assert_eq!(ready_state.remaining_transfer_cycle_count(), Some(0));
    assert!(ready_state.transfer_ready_to_finish());
}

#[test]
fn same_mode_multiplayer_control_rewrites_update_configured_timing_without_restarting_the_transfer() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .set_connected_device_count(&mut register_bank, 1)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2082)
        .unwrap();

    let initial_state = serial_controller.port_state(&register_bank).unwrap();
    let initial_generation = initial_state.active_transfer_generation().unwrap();

    serial_controller
        .write_serial_control(&mut register_bank, 0x2083)
        .unwrap();

    let reconfigured_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(reconfigured_state.active_transfer_generation(), Some(initial_generation));
    assert_eq!(reconfigured_state.remaining_transfer_cycle_count(), Some(10_998));
    assert_eq!(reconfigured_state.transfer_cycle_count(), Some(10_998));
    assert_eq!(reconfigured_state.configured_transfer_cycle_count(), Some(5_755));
}

#[test]
fn same_mode_multiplayer_control_rewrites_preserve_active_transfer_timing() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .set_connected_device_count(&mut register_bank, 1)
        .unwrap();
    serial_controller
        .write_multiplayer_send_data(&mut register_bank, 0xCAFE)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2082)
        .unwrap();

    serial_controller
        .write_serial_control(&mut register_bank, 0x2083)
        .unwrap();

    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 0,
            send_data: 0xCAFE,
            remaining_cycle_count: 10_998,
            total_cycle_count: 10_998,
        })
    );
    assert_eq!(
        serial_controller
            .port_state(&register_bank)
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(5_755)
    );
}

#[test]
fn same_mode_normal_8_control_rewrites_preserve_active_transfer_timing() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_8_data(&mut register_bank, 0x7A)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x4082)
        .unwrap();

    let initial_generation = serial_controller
        .port_state(&register_bank)
        .unwrap()
        .active_transfer_generation()
        .unwrap();

    serial_controller
        .write_serial_control(&mut register_bank, 0x4080)
        .unwrap();

    let reconfigured_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(reconfigured_state.active_transfer_generation(), Some(initial_generation));
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(reconfigured_state.configured_transfer_cycle_count(), Some(512));
}

#[test]
fn same_mode_normal_32_control_rewrites_preserve_active_transfer_timing() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_32_data(&mut register_bank, 0x5566_7788)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x5082)
        .unwrap();

    let initial_generation = serial_controller
        .port_state(&register_bank)
        .unwrap()
        .active_transfer_generation()
        .unwrap();

    serial_controller
        .write_serial_control(&mut register_bank, 0x5080)
        .unwrap();

    let reconfigured_state = serial_controller.port_state(&register_bank).unwrap();

    assert_eq!(reconfigured_state.active_transfer_generation(), Some(initial_generation));
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
    assert_eq!(reconfigured_state.configured_transfer_cycle_count(), Some(2_048));
}

#[test]
fn advances_normal_32_transfer_progress_until_finish_clears_the_countdown() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_32_data(&mut register_bank, 0x5566_7788)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x5082)
        .unwrap();

    assert!(!serial_controller.advance_transfer_cycles(128));
    let in_progress_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(in_progress_state.transfer_in_progress());
    assert_eq!(in_progress_state.remaining_transfer_cycle_count(), Some(128));
    assert!(!in_progress_state.transfer_ready_to_finish());

    assert!(serial_controller.advance_transfer_cycles(128));
    assert!(
        serial_controller
            .finish_transfer(&mut register_bank, GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 },)
            .unwrap()
    );
    let completed_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(!completed_state.transfer_in_progress());
    assert_eq!(completed_state.remaining_transfer_cycle_count(), None);
    assert!(!completed_state.transfer_ready_to_finish());
}

#[test]
fn local_serial_step_cycles_advance_normal_32_transfers_without_link_coordination() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_32_data(&mut register_bank, 0x5566_7788)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x5082)
        .unwrap();

    let first_step_outcome = serial_controller
        .step_local_transfer_cycles(&register_bank, 128)
        .unwrap();
    let first_step_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(first_step_outcome.advanced_transfer());
    assert!(!first_step_outcome.transfer_ready_to_finish());
    assert_eq!(first_step_outcome.transfer_ready_post_event_cycle_count(), None);
    assert_eq!(first_step_state.remaining_transfer_cycle_count(), Some(128));

    let second_step_outcome = serial_controller
        .step_local_transfer_cycles(&register_bank, 128)
        .unwrap();
    let second_step_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(second_step_outcome.advanced_transfer());
    assert!(second_step_outcome.transfer_ready_to_finish());
    assert_eq!(second_step_outcome.transfer_ready_post_event_cycle_count(), Some(0));
    assert_eq!(second_step_state.remaining_transfer_cycle_count(), Some(0));
    assert!(second_step_state.transfer_ready_to_finish());
}

#[test]
fn local_serial_step_cycles_record_remaining_cycles_after_transfer_becomes_ready() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_32_data(&mut register_bank, 0x5566_7788)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x5082)
        .unwrap();

    let step_outcome = serial_controller
        .step_local_transfer_cycles(&register_bank, 259)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(step_outcome.advanced_transfer());
    assert!(step_outcome.transfer_ready_to_finish());
    assert_eq!(step_outcome.transfer_ready_post_event_cycle_count(), Some(3));
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), Some(0));
    assert!(serial_port_state.transfer_ready_to_finish());
}

#[test]
fn activates_secondary_normal_8_transfers_with_primary_cycle_count() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_8_data(&mut register_bank, 0x7A)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x4000)
        .unwrap();

    serial_controller
        .activate_secondary_normal_transfer(&mut register_bank, 64)
        .unwrap();

    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

#[test]
fn activates_secondary_normal_8_transfers_with_raw_start_side_effects() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_8_data(&mut register_bank, 0x7A)
        .unwrap();
    register_bank.set_serial_control_register_value(0x4001);

    serial_controller
        .activate_secondary_normal_transfer(&mut register_bank, 64)
        .unwrap();

    assert_eq!(register_bank.serial_control(), 0x4085);
    assert_eq!(register_bank.mode_control(), 0x0001);
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x7A,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

#[test]
fn activates_secondary_normal_32_transfers_with_primary_cycle_count() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_32_data(&mut register_bank, 0x5566_7788)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x5000)
        .unwrap();

    serial_controller
        .activate_secondary_normal_transfer(&mut register_bank, 256)
        .unwrap();

    assert_eq!(register_bank.serial_control(), 0x5084);
    assert_eq!(
        serial_controller.active_transfer(&register_bank).unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
}

#[test]
fn restarting_a_normal_transfer_assigns_a_new_active_transfer_generation() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_normal_8_data(&mut register_bank, 0x7A)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x4082)
        .unwrap();

    let first_generation = serial_controller
        .port_state(&register_bank)
        .unwrap()
        .active_transfer_generation()
        .unwrap();
    let first_active_transfer = serial_controller
        .active_transfer(&register_bank)
        .unwrap()
        .unwrap();

    serial_controller
        .write_serial_control(&mut register_bank, 0x4000)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x4082)
        .unwrap();

    let restarted_state = serial_controller.port_state(&register_bank).unwrap();
    let restarted_generation = restarted_state.active_transfer_generation().unwrap();

    assert_eq!(restarted_state.active_transfer(), Some(first_active_transfer));
    assert!(restarted_generation > first_generation);
}

#[test]
fn local_serial_step_cycles_leave_multiplayer_countdown_ownership_to_the_link_layer() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .set_connected_device_count(&mut register_bank, 2)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x2082)
        .unwrap();

    let step_outcome = serial_controller
        .step_local_transfer_cycles(&register_bank, 16_241)
        .unwrap();
    let serial_port_state = serial_controller.port_state(&register_bank).unwrap();

    assert!(!step_outcome.advanced_transfer());
    assert!(!step_outcome.transfer_ready_to_finish());
    assert_eq!(serial_port_state.remaining_transfer_cycle_count(), Some(16_241));
    assert!(!serial_port_state.transfer_ready_to_finish());
}

fn read_halfword(
    register_bank: &GbaIoRegisterBank,
    register_offset: u16,
) -> u16 {
    register_bank.read_halfword(u32::from(register_offset)).unwrap()
}
