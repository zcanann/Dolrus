use emulation_gba_interrupts::GbaInterruptKind;

use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, arm_configured_game_pak_interrupt, arm_game_pak_wake_interrupt,
    arm_keypad_wake_interrupt, arm_serial_wake_interrupt, assert_pending_interrupt_state_when_ime_is_clear,
    assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown,
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown,
    assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown, build_bios_stop_request_machine, clear_master_interrupt_enable,
    rearm_keypad_wake_interrupt, rearm_serial_joybus_receive_interrupt,
};

#[test]
fn stopped_machine_resumes_mainline_execution_when_a_keypad_wake_irq_loses_ime_during_the_delivery_countdown() {
    assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Keypad.bit_mask(),
        6,
        arm_keypad_wake_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn stopped_machine_resumes_mainline_execution_when_a_serial_wake_irq_loses_ime_during_the_delivery_countdown() {
    assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Serial.bit_mask(),
        6,
        arm_serial_wake_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn stopped_machine_resumes_mainline_execution_when_a_game_pak_wake_irq_loses_ime_during_the_delivery_countdown() {
    assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        6,
        arm_game_pak_wake_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn stopped_machine_resumes_mainline_execution_when_a_configured_delay_game_pak_wake_irq_loses_ime_during_the_delivery_countdown() {
    assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_when_a_keypad_wake_irq_loses_ie_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Keypad.bit_mask(),
        6,
        arm_keypad_wake_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_when_a_serial_wake_irq_loses_ie_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Serial.bit_mask(),
        6,
        arm_serial_wake_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_when_a_game_pak_wake_irq_loses_ie_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        6,
        arm_game_pak_wake_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_when_a_configured_delay_game_pak_wake_irq_loses_ie_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_when_a_keypad_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Keypad.bit_mask(),
        GbaInterruptKind::Keypad.bit_mask(),
        6,
        arm_keypad_wake_interrupt,
        rearm_keypad_wake_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_when_a_serial_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Serial.bit_mask(),
        GbaInterruptKind::Serial.bit_mask(),
        6,
        arm_serial_wake_interrupt,
        rearm_serial_joybus_receive_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_with_a_serial_wake_irq_when_a_keypad_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Keypad.bit_mask(),
        GbaInterruptKind::Serial.bit_mask(),
        6,
        arm_keypad_wake_interrupt,
        arm_serial_wake_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_when_a_game_pak_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        6,
        arm_game_pak_wake_interrupt,
        arm_game_pak_wake_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_when_a_configured_delay_game_pak_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_with_a_configured_delay_game_pak_wake_irq_when_a_keypad_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Keypad.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_keypad_wake_interrupt,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_with_a_configured_delay_game_pak_wake_irq_when_a_serial_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Serial.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_serial_wake_interrupt,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_with_a_serial_wake_irq_when_a_configured_delay_game_pak_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::Serial.bit_mask(),
        6,
        arm_configured_game_pak_interrupt,
        arm_serial_wake_interrupt,
    );
}

#[test]
fn stopped_machine_stays_in_low_power_and_rearms_with_a_keypad_wake_irq_when_a_configured_delay_game_pak_wake_irq_loses_if_during_the_delivery_countdown() {
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
        &mut build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::Keypad.bit_mask(),
        6,
        arm_configured_game_pak_interrupt,
        arm_keypad_wake_interrupt,
    );
}
