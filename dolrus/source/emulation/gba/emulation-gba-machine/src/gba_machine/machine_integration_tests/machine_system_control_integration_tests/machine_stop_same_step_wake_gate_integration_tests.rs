use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES,
    CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, arm_configured_game_pak_interrupt, arm_game_pak_wake_interrupt, arm_keypad_wake_interrupt,
    arm_serial_joybus_receive_interrupt, arm_serial_wake_interrupt, build_bios_stop_request_machine, clear_interrupt_request, enter_stop_state,
};
use crate::GbaMachine;

const SHARED_SCANLINE_NON_WAKE_INTERRUPT_MASK: u16 =
    GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask();
const POST_REPLACEMENT_DIRECT_IRQ_DELAY_REMAINING_CYCLES: u32 = 4;

fn assert_stopped_machine_discards_a_stale_countdown_once_only_non_wake_shared_scanline_irqs_remain(
    mut machine: GbaMachine,
    initial_wake_interrupt_mask: u16,
    expected_initial_irq_delay_remaining_cycles: u32,
    arm_initial_wake_interrupt: impl FnOnce(&mut GbaMachine),
    expected_rearmed_irq_delay_remaining_cycles: u32,
    arm_rearmed_wake_interrupt: impl FnOnce(&mut GbaMachine),
) {
    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), initial_wake_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    arm_initial_wake_interrupt(&mut machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_initial_irq_delay_remaining_cycles)
    );

    clear_interrupt_request(&mut machine, initial_wake_interrupt_mask);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), SHARED_SCANLINE_NON_WAKE_INTERRUPT_MASK)?;
            register_bank.request_interrupts(SHARED_SCANLINE_NON_WAKE_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(POST_REPLACEMENT_DIRECT_IRQ_DELAY_REMAINING_CYCLES);
    machine.active_game_pak_irq_entry_delay_cycles = None;
    machine.pending_game_pak_irq_entry_delay_cycles = None;

    let discarded_countdown_step_outcome = machine.step(1).unwrap();

    assert_eq!(discarded_countdown_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), SHARED_SCANLINE_NON_WAKE_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();

    let still_stopped_step_outcome = machine.step(4).unwrap();

    assert_eq!(still_stopped_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    arm_rearmed_wake_interrupt(&mut machine);

    let rearmed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_rearmed_irq_delay_remaining_cycles)
    );

    let irq_entry_step_outcome = machine
        .step(expected_rearmed_irq_delay_remaining_cycles)
        .unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );

    let irq_vector_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_vector_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x33);
}

#[test]
fn stopped_machine_discards_a_plain_game_pak_wake_irq_countdown_once_only_shared_scanline_non_wake_irqs_remain() {
    let machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));
    assert_stopped_machine_discards_a_stale_countdown_once_only_non_wake_shared_scanline_irqs_remain(
        machine,
        GbaInterruptKind::GamePak.bit_mask(),
        6,
        arm_game_pak_wake_interrupt,
        6,
        arm_keypad_wake_interrupt,
    );
}

#[test]
fn stopped_machine_discards_a_configured_delay_game_pak_wake_irq_countdown_once_only_shared_scanline_non_wake_irqs_remain() {
    let machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));
    assert_stopped_machine_discards_a_stale_countdown_once_only_non_wake_shared_scanline_irqs_remain(
        machine,
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        |machine| {
            machine
                .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
                .unwrap();
        },
        6,
        arm_keypad_wake_interrupt,
    );
}

#[test]
fn stopped_machine_discards_a_serial_wake_irq_countdown_once_only_shared_scanline_non_wake_irqs_remain() {
    let machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));
    assert_stopped_machine_discards_a_stale_countdown_once_only_non_wake_shared_scanline_irqs_remain(
        machine,
        GbaInterruptKind::Serial.bit_mask(),
        6,
        arm_serial_joybus_receive_interrupt,
        6,
        arm_keypad_wake_interrupt,
    );
}

#[test]
fn stopped_machine_discards_a_keypad_wake_irq_countdown_once_only_shared_scanline_non_wake_irqs_remain() {
    let machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));
    assert_stopped_machine_discards_a_stale_countdown_once_only_non_wake_shared_scanline_irqs_remain(
        machine,
        GbaInterruptKind::Keypad.bit_mask(),
        6,
        arm_keypad_wake_interrupt,
        6,
        arm_serial_wake_interrupt,
    );
}

#[test]
fn stopped_machine_rearms_with_a_fresh_plain_game_pak_wake_irq_after_discarding_a_stale_countdown_for_shared_scanline_non_wake_irqs() {
    let machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));
    assert_stopped_machine_discards_a_stale_countdown_once_only_non_wake_shared_scanline_irqs_remain(
        machine,
        GbaInterruptKind::Keypad.bit_mask(),
        6,
        arm_keypad_wake_interrupt,
        6,
        arm_game_pak_wake_interrupt,
    );
}

#[test]
fn stopped_machine_rearms_with_a_fresh_configured_delay_game_pak_wake_irq_after_discarding_a_stale_countdown_for_shared_scanline_non_wake_irqs() {
    let machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));
    assert_stopped_machine_discards_a_stale_countdown_once_only_non_wake_shared_scanline_irqs_remain(
        machine,
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        |machine| {
            machine
                .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
                .unwrap();
        },
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
    );
}
