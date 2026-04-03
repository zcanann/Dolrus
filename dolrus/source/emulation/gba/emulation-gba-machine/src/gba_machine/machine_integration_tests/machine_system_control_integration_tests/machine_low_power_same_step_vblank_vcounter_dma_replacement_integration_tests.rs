use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::GBA_IO_REGISTER_IE_OFFSET;

use super::super::machine_test_support::{
    GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, configure_dma_registers, step_machine_until_executed_arm7tdmi_instruction_count, write_halfword,
};
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, arm_keypad_wake_interrupt, arm_timer0_interrupt,
    assert_interrupt_request_is_clear_when_cpu_irq_is_masked, assert_interrupt_request_is_clear_when_ime_is_clear, assert_irq_entry_after_cpu_irq_is_unmasked,
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store, assert_pending_interrupt_state_when_cpu_irq_is_masked,
    assert_pending_interrupt_state_when_ime_is_clear, build_bios_halt_request_machine, build_bios_stop_request_machine, clear_interrupt_request_via_cpu_store,
    clear_master_interrupt_enable, enter_stop_state, mask_cpu_interrupts,
};

const SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK: u16 =
    GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask();
const SHARED_VBLANK_VCOUNTER_POST_EDGE_CYCLE_COUNT: u32 = 3;
const PRESTAGED_SHARED_VBLANK_VCOUNTER_REPLACEMENT_STEP_CYCLE_COUNT: u32 = 4;

fn configure_shared_vblank_vcounter_dma_replacement_interrupts(machine: &mut crate::GbaMachine) {
    write_halfword(machine, 0x0200_00B0, 0x8E8E);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(machine, GbaDmaChannelId::Dma0, 0x0200_00B0, 0x0300_00B0, 1, 0xD000);
}

fn cycles_until_shared_vblank_vcounter_edge_with_post_edge_cycles_from_current_state(machine: &crate::GbaMachine) -> u32 {
    let remaining_phase_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    let (current_scanline, current_phase_is_hblank) = machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            Ok((
                u32::from(register_bank.vertical_count()),
                machine
                    .ppu_controller
                    .read_display_status(register_bank)?
                    .in_hblank(),
            ))
        })
        .unwrap();

    let scanlines_until_shared_edge = 160u32.checked_sub(current_scanline + 1).unwrap();
    let cycles_until_next_scanline_start = if current_phase_is_hblank {
        remaining_phase_cycle_count
    } else {
        remaining_phase_cycle_count + (GBA_PPU_SCANLINE_CYCLE_COUNT - GBA_PPU_HDRAW_CYCLE_COUNT)
    };

    cycles_until_next_scanline_start + (scanlines_until_shared_edge * GBA_PPU_SCANLINE_CYCLE_COUNT) + SHARED_VBLANK_VCOUNTER_POST_EDGE_CYCLE_COUNT
}

fn prestage_machine_ppu_near_shared_vblank_vcounter_edge(machine: &mut crate::GbaMachine) {
    let pre_stage_cycle_count = cycles_until_shared_vblank_vcounter_edge_with_post_edge_cycles_from_current_state(machine)
        - PRESTAGED_SHARED_VBLANK_VCOUNTER_REPLACEMENT_STEP_CYCLE_COUNT;

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .step(register_bank, pre_stage_cycle_count)
        })
        .unwrap();
}

#[test]
fn halted_machine_services_same_step_vblank_vcounter_and_vblank_dma_replacement_irqs_after_a_stale_timer0_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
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

    prestage_machine_ppu_near_shared_vblank_vcounter_edge(&mut machine);
    configure_shared_vblank_vcounter_dma_replacement_interrupts(&mut machine);

    let shared_vblank_replacement_step_outcome = machine
        .step(PRESTAGED_SHARED_VBLANK_VCOUNTER_REPLACEMENT_STEP_CYCLE_COUNT)
        .unwrap();

    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(shared_vblank_replacement_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(shared_vblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn halted_machine_services_same_step_vblank_vcounter_and_vblank_dma_replacement_irqs_after_a_stale_timer0_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake()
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

    prestage_machine_ppu_near_shared_vblank_vcounter_edge(&mut machine);
    configure_shared_vblank_vcounter_dma_replacement_interrupts(&mut machine);

    let shared_vblank_replacement_step_outcome = machine
        .step(PRESTAGED_SHARED_VBLANK_VCOUNTER_REPLACEMENT_STEP_CYCLE_COUNT)
        .unwrap();

    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(shared_vblank_replacement_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(shared_vblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK, 7);
}

#[test]
fn stopped_machine_services_same_step_vblank_vcounter_and_vblank_dma_replacement_irqs_after_a_stale_keypad_wake_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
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

    prestage_machine_ppu_near_shared_vblank_vcounter_edge(&mut machine);
    configure_shared_vblank_vcounter_dma_replacement_interrupts(&mut machine);

    let shared_vblank_replacement_step_outcome = machine
        .step(PRESTAGED_SHARED_VBLANK_VCOUNTER_REPLACEMENT_STEP_CYCLE_COUNT)
        .unwrap();

    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(shared_vblank_replacement_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(shared_vblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn stopped_machine_services_same_step_vblank_vcounter_and_vblank_dma_replacement_irqs_after_a_stale_keypad_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake()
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

    prestage_machine_ppu_near_shared_vblank_vcounter_edge(&mut machine);
    configure_shared_vblank_vcounter_dma_replacement_interrupts(&mut machine);

    let shared_vblank_replacement_step_outcome = machine
        .step(PRESTAGED_SHARED_VBLANK_VCOUNTER_REPLACEMENT_STEP_CYCLE_COUNT)
        .unwrap();

    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        shared_vblank_replacement_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(shared_vblank_replacement_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(shared_vblank_replacement_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK);

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, SHARED_VBLANK_VCOUNTER_DMA_REPLACEMENT_INTERRUPT_MASK, 7);
}
