use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET, GbaIoRegisterBank};

use crate::{GBA_KEY_MASK, GbaInputController, GbaKey, GbaKeyControl, GbaKeyInterruptCondition};

#[test]
fn decodes_key_control_register_bits() {
    let key_control = GbaKeyControl::new(0xC203);

    assert_eq!(key_control.register_value(), 0xC203);
    assert_eq!(
        key_control.selected_keys_mask(),
        GbaKey::A.bit_mask() | GbaKey::B.bit_mask() | GbaKey::L.bit_mask()
    );
    assert!(key_control.keypad_irq_enabled());
    assert_eq!(key_control.interrupt_condition(), GbaKeyInterruptCondition::AllSelected);
    assert!(key_control.interrupt_condition_matches(GbaKey::A.bit_mask() | GbaKey::B.bit_mask() | GbaKey::L.bit_mask()));
    assert!(!key_control.interrupt_condition_matches(GbaKey::A.bit_mask() | GbaKey::B.bit_mask()));
}

#[test]
fn mirrors_pressed_keys_into_the_active_low_keyinput_register() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut input_controller = GbaInputController::new();

    input_controller.press_key(&mut register_bank, GbaKey::A);
    input_controller.press_key(&mut register_bank, GbaKey::Start);

    assert_eq!(register_bank.key_input(), GBA_KEY_MASK ^ (GbaKey::A.bit_mask() | GbaKey::Start.bit_mask()));
    assert_eq!(input_controller.pressed_keys_mask(), GbaKey::A.bit_mask() | GbaKey::Start.bit_mask());
    assert!(input_controller.is_key_pressed(GbaKey::A));
    assert!(!input_controller.is_key_pressed(GbaKey::B));

    input_controller.release_key(&mut register_bank, GbaKey::A);

    assert_eq!(register_bank.key_input(), GBA_KEY_MASK ^ GbaKey::Start.bit_mask());
}

#[test]
fn does_not_request_a_keypad_irq_when_key_irqs_are_disabled() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut input_controller = GbaInputController::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET), GbaKey::A.bit_mask() | GbaKey::B.bit_mask())
        .unwrap();

    let keypad_interrupt_requested = input_controller.press_key(&mut register_bank, GbaKey::A);

    assert!(!keypad_interrupt_requested);
    assert_eq!(register_bank.interrupt_request(), 0x0000);
}

#[test]
fn requests_a_keypad_irq_when_any_selected_key_is_pressed() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut input_controller = GbaInputController::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET), 0x4000 | GbaKey::A.bit_mask() | GbaKey::B.bit_mask())
        .unwrap();

    assert!(!input_controller.press_key(&mut register_bank, GbaKey::L));

    let keypad_interrupt_requested = input_controller.press_key(&mut register_bank, GbaKey::B);

    assert!(keypad_interrupt_requested);
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
}

#[test]
fn requests_a_keypad_irq_once_per_matching_all_selected_transition() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut input_controller = GbaInputController::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET), 0xC000 | GbaKey::A.bit_mask() | GbaKey::B.bit_mask())
        .unwrap();

    assert!(!input_controller.press_key(&mut register_bank, GbaKey::A));
    assert_eq!(register_bank.interrupt_request(), 0x0000);

    assert!(input_controller.press_key(&mut register_bank, GbaKey::B));
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
    assert!(!input_controller.refresh_keypad_interrupt(&mut register_bank));

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Keypad.bit_mask())
        .unwrap();
    assert!(!input_controller.release_key(&mut register_bank, GbaKey::B));
    assert_eq!(register_bank.interrupt_request(), 0x0000);

    assert!(input_controller.press_key(&mut register_bank, GbaKey::B));
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
}

#[test]
fn reevaluates_the_current_pressed_keys_when_key_control_changes() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut input_controller = GbaInputController::new();

    assert!(!input_controller.press_key(&mut register_bank, GbaKey::A));
    assert_eq!(register_bank.key_input(), GBA_KEY_MASK ^ GbaKey::A.bit_mask());
    assert_eq!(register_bank.interrupt_request(), 0x0000);

    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET), 0x4000 | GbaKey::A.bit_mask())
        .unwrap();

    let keypad_interrupt_requested = input_controller.refresh_keypad_interrupt(&mut register_bank);

    assert!(keypad_interrupt_requested);
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
}

#[test]
fn key_control_mmio_writes_route_through_the_input_controller() {
    let mut register_bank = GbaIoRegisterBank::new();
    let mut input_controller = GbaInputController::new();

    assert!(!input_controller.press_key(&mut register_bank, GbaKey::A));

    let observed_key_control = input_controller
        .write_mmio_halfword(&mut register_bank, GBA_IO_REGISTER_KEYCNT_OFFSET, 0x7C01)
        .unwrap();

    assert_eq!(observed_key_control, 0x4001);
    assert_eq!(register_bank.key_control(), 0x4001);
    assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
}
