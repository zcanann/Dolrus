use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMULTI0_OFFSET,
    GBA_IO_REGISTER_SIOMULTI1_OFFSET, GBA_IO_REGISTER_SIOMULTI2_OFFSET, GBA_IO_REGISTER_SIOMULTI3_OFFSET, GbaIoRegisterBank,
};

use crate::{GbaSerialControl, GbaSerialController, GbaSerialMode, GbaSerialMultiplayerBaudRate};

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
    assert!(serial_control.multiplayer_slave());
    assert!(serial_control.multiplayer_ready());
    assert_eq!(serial_control.multiplayer_id(), 3);
    assert!(serial_control.multiplayer_error());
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

    assert_eq!(gpio_mode_control, 0x81FF);
    assert_eq!(normal_mode_control, 0x01FF);
    assert_eq!(serial_controller.mode(), GbaSerialMode::Normal8);
}

#[test]
fn writes_multiplayer_serial_control_and_updates_rcnt_lines() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller.set_multiplayer_device_id(&mut register_bank, 2);

    let stored_serial_control = serial_controller
        .write_serial_control(&mut register_bank, 0x2000)
        .unwrap();

    assert_eq!(serial_controller.mode(), GbaSerialMode::Multiplayer);
    assert_eq!(stored_serial_control, 0x202C);
    assert_eq!(register_bank.serial_control(), 0x202C);
    assert_eq!(register_bank.mode_control(), 0x0005);
    assert_eq!(serial_controller.transfer_cycle_count(&register_bank).unwrap(), Some(31_976));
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

    assert_eq!(serial_controller.mode(), GbaSerialMode::Multiplayer);
    assert_eq!(stored_serial_control, 0x208C);
    assert_eq!(register_bank.mode_control(), 0x0000);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF);
}

#[test]
fn finishes_multiplayer_transfers_and_requests_serial_interrupts() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x6080)
        .unwrap();

    let interrupt_requested = serial_controller
        .finish_multiplayer_transfer(&mut register_bank, [0x1111, 0x2222, 0x3333, 0x4444])
        .unwrap();

    assert!(interrupt_requested);
    assert_eq!(register_bank.serial_control(), 0x600C);
    assert_eq!(register_bank.mode_control(), 0x0001);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0x1111);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0x2222);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0x3333);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0x4444);
}

#[test]
fn finishes_normal_32_transfers_and_requests_serial_interrupts() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut serial_controller = GbaSerialController::new();
    serial_controller
        .write_mode_control(&mut register_bank, 0x0000)
        .unwrap();
    serial_controller
        .write_serial_control(&mut register_bank, 0x5082)
        .unwrap();

    let interrupt_requested = serial_controller
        .finish_normal_32_transfer(&mut register_bank, 0x1122_3344)
        .unwrap();

    assert!(interrupt_requested);
    assert_eq!(register_bank.serial_control(), 0x5006);
    assert_eq!(serial_controller.transfer_cycle_count(&register_bank).unwrap(), Some(256));
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Serial.bit_mask());
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIODATA32_LO_OFFSET), 0x3344);
    assert_eq!(read_halfword(&register_bank, GBA_IO_REGISTER_SIODATA32_HI_OFFSET), 0x1122);
}

fn read_halfword(
    register_bank: &GbaIoRegisterBank,
    register_offset: u16,
) -> u16 {
    register_bank.read_halfword(u32::from(register_offset)).unwrap()
}
