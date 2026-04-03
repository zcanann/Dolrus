use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::GBA_IO_REGISTER_IE_OFFSET;

use super::super::machine_test_support::step_machine_until_executed_arm7tdmi_instruction_count;
use super::super::machine_test_support::{GBA_PPU_HDRAW_CYCLE_COUNT, configure_dma_registers, write_halfword};
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, arm_keypad_wake_interrupt, arm_timer0_interrupt,
    assert_interrupt_request_is_clear_when_cpu_irq_is_masked, assert_interrupt_request_is_clear_when_ime_is_clear, assert_irq_entry_after_cpu_irq_is_unmasked,
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store, assert_pending_interrupt_state_when_cpu_irq_is_masked,
    assert_pending_interrupt_state_when_ime_is_clear, build_bios_halt_request_machine, build_bios_stop_request_machine, clear_interrupt_request_via_cpu_store,
    clear_master_interrupt_enable, enter_stop_state, mask_cpu_interrupts,
};

const SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK: u16 = GbaInterruptKind::HBlank.bit_mask() | GbaDmaChannelId::Dma2.interrupt_kind().bit_mask();
const SHARED_HBLANK_POST_EDGE_CYCLE_COUNT: u32 = 3;

fn configure_hblank_dma_replacement_interrupts(machine: &mut crate::GbaMachine) {
    write_halfword(machine, 0x0200_00A0, 0x5A5A);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0010)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(machine, GbaDmaChannelId::Dma2, 0x0200_00A0, 0x0300_00A0, 1, 0xE000);
}

fn cycles_until_next_hblank_with_post_edge_cycles(machine: &crate::GbaMachine) -> u32 {
    let remaining_phase_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    let current_phase_is_hblank = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            Ok(machine
                .ppu_controller
                .read_display_status(register_bank)?
                .in_hblank())
        })
        .unwrap();

    let cycles_until_hblank = if current_phase_is_hblank {
        remaining_phase_cycle_count + GBA_PPU_HDRAW_CYCLE_COUNT
    } else {
        remaining_phase_cycle_count
    };

    cycles_until_hblank + SHARED_HBLANK_POST_EDGE_CYCLE_COUNT
}

#[test]
fn halted_machine_services_same_step_hblank_and_hblank_dma_replacement_irqs_after_a_stale_timer0_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
 {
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

    configure_hblank_dma_replacement_interrupts(&mut machine);

    let shared_hblank_replacement_step_outcome = machine
        .step(cycles_until_next_hblank_with_post_edge_cycles(&machine))
        .unwrap();

    assert_eq!(
        shared_hblank_replacement_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(shared_hblank_replacement_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(shared_hblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn halted_machine_services_same_step_hblank_and_hblank_dma_replacement_irqs_after_a_stale_timer0_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake()
 {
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

    configure_hblank_dma_replacement_interrupts(&mut machine);

    let shared_hblank_replacement_step_outcome = machine
        .step(cycles_until_next_hblank_with_post_edge_cycles(&machine))
        .unwrap();

    assert_eq!(
        shared_hblank_replacement_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(shared_hblank_replacement_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(shared_hblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK, 7);
}

#[test]
fn stopped_machine_services_same_step_hblank_and_hblank_dma_replacement_irqs_after_a_stale_keypad_wake_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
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

    configure_hblank_dma_replacement_interrupts(&mut machine);

    let shared_hblank_replacement_step_outcome = machine
        .step(cycles_until_next_hblank_with_post_edge_cycles(&machine))
        .unwrap();

    assert_eq!(
        shared_hblank_replacement_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(shared_hblank_replacement_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(shared_hblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn stopped_machine_services_same_step_hblank_and_hblank_dma_replacement_irqs_after_a_stale_keypad_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake()
 {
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

    configure_hblank_dma_replacement_interrupts(&mut machine);

    let shared_hblank_replacement_step_outcome = machine
        .step(cycles_until_next_hblank_with_post_edge_cycles(&machine))
        .unwrap();

    assert_eq!(
        shared_hblank_replacement_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(shared_hblank_replacement_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(shared_hblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, SHARED_HBLANK_REPLACEMENT_INTERRUPT_MASK, 7);
}
