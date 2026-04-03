use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::GBA_IO_REGISTER_IE_OFFSET;
use emulation_gba_timers::GbaTimerId;

use super::super::machine_test_support::{configure_dma_registers, step_machine_until_executed_arm7tdmi_instruction_count, write_word};
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, arm_keypad_wake_interrupt, arm_timer0_interrupt,
    assert_interrupt_request_is_clear_when_cpu_irq_is_masked, assert_interrupt_request_is_clear_when_ime_is_clear, assert_irq_entry_after_cpu_irq_is_unmasked,
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store, assert_pending_interrupt_state_when_cpu_irq_is_masked,
    assert_pending_interrupt_state_when_ime_is_clear, build_bios_halt_request_machine, build_bios_stop_request_machine, clear_interrupt_request_via_cpu_store,
    clear_master_interrupt_enable, enter_stop_state, mask_cpu_interrupts,
};

const AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK: u16 = GbaDmaChannelId::Dma1.interrupt_kind().bit_mask();
const AUDIO_DMA_REPLACEMENT_STEP_CYCLE_COUNT: u32 = 4;
const AUDIO_DMA_SOURCE_ADDRESS: u32 = 0x0200_00D0;
const AUDIO_DMA_FIFO_A_ADDRESS: u32 = 0x0400_00A0;

fn configure_audio_dma_replacement_interrupt(machine: &mut crate::GbaMachine) {
    write_word(machine, AUDIO_DMA_SOURCE_ADDRESS, 0x1122_3344);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK)?;
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, emulation_gba_audio::GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
        })
        .unwrap();
    configure_dma_registers(machine, GbaDmaChannelId::Dma1, AUDIO_DMA_SOURCE_ADDRESS, AUDIO_DMA_FIFO_A_ADDRESS, 1, 0xF640);
}

#[test]
fn halted_machine_services_a_same_step_audio_dma_completion_irq_after_a_stale_timer0_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake() {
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

    configure_audio_dma_replacement_interrupt(&mut machine);

    let same_step_audio_dma_replacement_step_outcome = machine.step(AUDIO_DMA_REPLACEMENT_STEP_CYCLE_COUNT).unwrap();

    assert_eq!(same_step_audio_dma_replacement_step_outcome.special_dma_activation_count(), 1);
    assert_eq!(same_step_audio_dma_replacement_step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn halted_machine_services_a_same_step_audio_dma_completion_irq_after_a_stale_timer0_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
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

    configure_audio_dma_replacement_interrupt(&mut machine);

    let same_step_audio_dma_replacement_step_outcome = machine.step(AUDIO_DMA_REPLACEMENT_STEP_CYCLE_COUNT).unwrap();

    assert_eq!(same_step_audio_dma_replacement_step_outcome.special_dma_activation_count(), 1);
    assert_eq!(same_step_audio_dma_replacement_step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK, 7);
}

#[test]
fn stopped_machine_services_a_same_step_audio_dma_completion_irq_after_a_stale_keypad_wake_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
 {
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

    configure_audio_dma_replacement_interrupt(&mut machine);

    let same_step_audio_dma_replacement_step_outcome = machine.step(AUDIO_DMA_REPLACEMENT_STEP_CYCLE_COUNT).unwrap();

    assert_eq!(same_step_audio_dma_replacement_step_outcome.special_dma_activation_count(), 1);
    assert_eq!(same_step_audio_dma_replacement_step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn stopped_machine_services_a_same_step_audio_dma_completion_irq_after_a_stale_keypad_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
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

    configure_audio_dma_replacement_interrupt(&mut machine);

    let same_step_audio_dma_replacement_step_outcome = machine.step(AUDIO_DMA_REPLACEMENT_STEP_CYCLE_COUNT).unwrap();

    assert_eq!(same_step_audio_dma_replacement_step_outcome.special_dma_activation_count(), 1);
    assert_eq!(same_step_audio_dma_replacement_step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, AUDIO_DMA_REPLACEMENT_INTERRUPT_MASK, 7);
}
