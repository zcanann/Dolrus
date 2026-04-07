use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::GBA_IO_REGISTER_IE_OFFSET;
use emulation_gba_serial::GbaSerialTransferCompletion;

use super::super::machine_test_support::step_machine_until_executed_arm7tdmi_instruction_count;
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, arm_keypad_wake_interrupt, arm_timer0_interrupt,
    assert_interrupt_request_is_clear_when_cpu_irq_is_masked, assert_interrupt_request_is_clear_when_ime_is_clear, assert_irq_entry_after_cpu_irq_is_unmasked,
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store, assert_pending_interrupt_state_when_cpu_irq_is_masked,
    assert_pending_interrupt_state_when_ime_is_clear, build_bios_halt_request_machine, build_bios_stop_request_machine, clear_interrupt_request_via_cpu_store,
    clear_master_interrupt_enable, enter_stop_state, mask_cpu_interrupts,
};
use crate::GbaMachine;

const SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK: u16 = GbaInterruptKind::Serial.bit_mask();
const SERIAL_COMPLETION_REPLACEMENT_STEP_CYCLE_COUNT: u32 = 4;
const SERIAL_COMPLETION_REPLACEMENT_TRANSFER_CYCLE_COUNT: u32 = 1;
const SERIAL_COMPLETION_REPLACEMENT_RECEIVED_NORMAL_8_VALUE: u8 = 0x12;
const SERIAL_COMPLETION_REPLACEMENT_SEND_NORMAL_8_VALUE: u8 = 0x7A;
const SERIAL_COMPLETION_REPLACEMENT_RECEIVED_NORMAL_32_VALUE: u32 = 0x1122_3344;
const SERIAL_COMPLETION_REPLACEMENT_SEND_NORMAL_32_VALUE: u32 = 0x5566_7788;
const SERIAL_COMPLETION_REPLACEMENT_MULTIPLAYER_RECEIVED_DATA: [u16; 4] = [0x1111, 0x2222, 0x3333, 0x4444];
const SERIAL_COMPLETION_REPLACEMENT_MULTIPLAYER_SEND_VALUE: u16 = 0x7788;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SerialCompletionSurface {
    Normal8,
    Normal32,
    Multiplayer,
}

fn serial_completion_surfaces() -> [SerialCompletionSurface; 3] {
    [
        SerialCompletionSurface::Normal8,
        SerialCompletionSurface::Normal32,
        SerialCompletionSurface::Multiplayer,
    ]
}

fn configure_same_step_serial_completion_replacement(
    machine: &mut GbaMachine,
    serial_completion_surface: SerialCompletionSurface,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK)
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    match serial_completion_surface {
        SerialCompletionSurface::Normal8 => {
            assert_eq!(
                machine
                    .write_serial_normal_8_data(SERIAL_COMPLETION_REPLACEMENT_SEND_NORMAL_8_VALUE)
                    .unwrap(),
                SERIAL_COMPLETION_REPLACEMENT_SEND_NORMAL_8_VALUE
            );
            machine.write_serial_control(0x4002).unwrap();
            machine
                .activate_secondary_normal_transfer(SERIAL_COMPLETION_REPLACEMENT_TRANSFER_CYCLE_COUNT)
                .unwrap();
        }
        SerialCompletionSurface::Normal32 => {
            assert_eq!(
                machine
                    .write_serial_normal_32_data(SERIAL_COMPLETION_REPLACEMENT_SEND_NORMAL_32_VALUE)
                    .unwrap(),
                SERIAL_COMPLETION_REPLACEMENT_SEND_NORMAL_32_VALUE
            );
            assert_eq!(machine.write_serial_control(0x5002).unwrap(), 0x5006);
            machine
                .activate_secondary_normal_transfer(SERIAL_COMPLETION_REPLACEMENT_TRANSFER_CYCLE_COUNT)
                .unwrap();
        }
        SerialCompletionSurface::Multiplayer => {
            assert_eq!(
                machine
                    .write_serial_multiplayer_send_data(SERIAL_COMPLETION_REPLACEMENT_MULTIPLAYER_SEND_VALUE)
                    .unwrap(),
                SERIAL_COMPLETION_REPLACEMENT_MULTIPLAYER_SEND_VALUE
            );
            assert_eq!(machine.write_serial_control(0x6080).unwrap(), 0x608C);
        }
    }
}

fn finish_same_step_serial_completion_replacement(
    machine: &mut GbaMachine,
    serial_completion_surface: SerialCompletionSurface,
) {
    match serial_completion_surface {
        SerialCompletionSurface::Normal8 => {
            let same_step_serial_completion_step_outcome = machine
                .step(SERIAL_COMPLETION_REPLACEMENT_STEP_CYCLE_COUNT)
                .unwrap();

            assert!(
                same_step_serial_completion_step_outcome
                    .serial_step_outcome()
                    .advanced_transfer()
            );
            assert!(
                same_step_serial_completion_step_outcome
                    .serial_step_outcome()
                    .transfer_ready_to_finish()
            );
            assert_eq!(
                same_step_serial_completion_step_outcome
                    .serial_step_outcome()
                    .transfer_ready_post_event_cycle_count(),
                Some(SERIAL_COMPLETION_REPLACEMENT_STEP_CYCLE_COUNT - SERIAL_COMPLETION_REPLACEMENT_TRANSFER_CYCLE_COUNT)
            );
            assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
            assert!(
                machine
                    .finish_serial_transfer(
                        GbaSerialTransferCompletion::Normal8 {
                            received_value: SERIAL_COMPLETION_REPLACEMENT_RECEIVED_NORMAL_8_VALUE,
                        },
                        same_step_serial_completion_step_outcome
                            .serial_step_outcome()
                            .transfer_ready_post_event_cycle_count(),
                    )
                    .unwrap()
            );
        }
        SerialCompletionSurface::Normal32 => {
            let same_step_serial_completion_step_outcome = machine
                .step(SERIAL_COMPLETION_REPLACEMENT_STEP_CYCLE_COUNT)
                .unwrap();

            assert!(
                same_step_serial_completion_step_outcome
                    .serial_step_outcome()
                    .advanced_transfer()
            );
            assert!(
                same_step_serial_completion_step_outcome
                    .serial_step_outcome()
                    .transfer_ready_to_finish()
            );
            assert_eq!(
                same_step_serial_completion_step_outcome
                    .serial_step_outcome()
                    .transfer_ready_post_event_cycle_count(),
                Some(SERIAL_COMPLETION_REPLACEMENT_STEP_CYCLE_COUNT - SERIAL_COMPLETION_REPLACEMENT_TRANSFER_CYCLE_COUNT)
            );
            assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
            assert!(
                machine
                    .finish_serial_transfer(
                        GbaSerialTransferCompletion::Normal32 {
                            received_value: SERIAL_COMPLETION_REPLACEMENT_RECEIVED_NORMAL_32_VALUE,
                        },
                        same_step_serial_completion_step_outcome
                            .serial_step_outcome()
                            .transfer_ready_post_event_cycle_count(),
                    )
                    .unwrap()
            );
        }
        SerialCompletionSurface::Multiplayer => {
            assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
            assert!(machine.advance_serial_transfer_cycles(31_976));
            assert!(
                machine
                    .finish_serial_transfer(
                        GbaSerialTransferCompletion::Multiplayer {
                            received_data: SERIAL_COMPLETION_REPLACEMENT_MULTIPLAYER_RECEIVED_DATA,
                        },
                        Some(SERIAL_COMPLETION_REPLACEMENT_STEP_CYCLE_COUNT),
                    )
                    .unwrap()
            );
        }
    }
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
}

#[test]
fn halted_machine_services_a_same_step_serial_completion_irq_after_a_stale_timer0_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake() {
    for serial_completion_surface in serial_completion_surfaces() {
        let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

        let halt_request_step_outcome = machine.step(8).unwrap();

        assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);

        mask_cpu_interrupts(&mut machine);
        arm_timer0_interrupt(&mut machine);

        let resumed_halt_step_outcome = machine.step(1).unwrap();

        assert_eq!(resumed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 1);
        assert_eq!(machine.arm7tdmi_low_power_state, None);
        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Timer0.bit_mask());

        clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Timer0.bit_mask());

        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_interrupt_request_is_clear_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Timer0.bit_mask());

        configure_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);
        finish_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);

        assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK);
        assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK, 6);
    }
}

#[test]
fn halted_machine_services_a_same_step_serial_completion_irq_after_a_stale_timer0_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
    for serial_completion_surface in serial_completion_surfaces() {
        let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

        let halt_request_step_outcome = machine.step(8).unwrap();

        assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);

        clear_master_interrupt_enable(&mut machine);
        arm_timer0_interrupt(&mut machine);
        clear_master_interrupt_enable(&mut machine);

        let resumed_halt_step_outcome = machine.step(1).unwrap();

        assert_eq!(resumed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 1);
        assert_eq!(machine.arm7tdmi_low_power_state, None);
        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::Timer0.bit_mask());

        clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Timer0.bit_mask());

        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_interrupt_request_is_clear_when_ime_is_clear(&machine, GbaInterruptKind::Timer0.bit_mask());

        configure_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);
        finish_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);

        assert_pending_interrupt_state_when_ime_is_clear(&machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK);
        assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK, 7);
    }
}

#[test]
fn stopped_machine_services_a_same_step_serial_completion_irq_after_a_stale_keypad_wake_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake() {
    for serial_completion_surface in serial_completion_surfaces() {
        let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

        enter_stop_state(&mut machine);
        mask_cpu_interrupts(&mut machine);
        arm_keypad_wake_interrupt(&mut machine);

        let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

        assert_eq!(executed_instruction_count, 1);
        assert_eq!(machine.arm7tdmi_low_power_state, None);
        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Keypad.bit_mask());

        clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Keypad.bit_mask());

        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_interrupt_request_is_clear_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Keypad.bit_mask());

        configure_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);
        finish_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);

        assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK);
        assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK, 6);
    }
}

#[test]
fn stopped_machine_services_a_same_step_serial_completion_irq_after_a_stale_keypad_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
    for serial_completion_surface in serial_completion_surfaces() {
        let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

        enter_stop_state(&mut machine);
        clear_master_interrupt_enable(&mut machine);
        arm_keypad_wake_interrupt(&mut machine);
        clear_master_interrupt_enable(&mut machine);

        let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

        assert_eq!(executed_instruction_count, 1);
        assert_eq!(machine.arm7tdmi_low_power_state, None);
        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::Keypad.bit_mask());

        clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Keypad.bit_mask());

        assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
        assert_interrupt_request_is_clear_when_ime_is_clear(&machine, GbaInterruptKind::Keypad.bit_mask());

        configure_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);
        finish_same_step_serial_completion_replacement(&mut machine, serial_completion_surface);

        assert_pending_interrupt_state_when_ime_is_clear(&machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK);
        assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, SERIAL_COMPLETION_REPLACEMENT_INTERRUPT_MASK, 7);
    }
}
