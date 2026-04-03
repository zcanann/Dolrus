use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};
use emulation_gba_timers::GbaTimerId;

use super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::machine_test_support::{GBA_PPU_SCANLINE_CYCLE_COUNT, configure_dma_registers, write_halfword};
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES,
    CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, arm_serial_joybus_receive_interrupt, build_bios_halt_request_machine, clear_interrupt_request,
};

#[test]
fn halted_machine_rearms_with_a_timer1_irq_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_a_timer1_overflow_arrives_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::Timer1.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x00C0)
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let timer_rearm_step_outcome = machine.step(4).unwrap();

    assert_eq!(timer_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer1.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_a_timer1_irq_when_a_pending_serial_irq_is_cleared_before_a_timer1_overflow_arrives_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::Timer1.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x00C0)
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let timer_rearm_step_outcome = machine.step(4).unwrap();

    assert_eq!(timer_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer1.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_an_hblank_irq_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_hblank_begins_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::HBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0010)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let hblank_post_edge_cycle_count = 3;
    let hblank_rearm_step_outcome = machine
        .step(machine.ppu_controller.cycles_until_next_phase_edge() + hblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(hblank_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        hblank_rearm_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::HBlank.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_an_hblank_irq_when_a_pending_serial_irq_is_cleared_before_hblank_begins_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::HBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0010)?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let hblank_post_edge_cycle_count = 3;
    let hblank_rearm_step_outcome = machine
        .step(machine.ppu_controller.cycles_until_next_phase_edge() + hblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(hblank_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        hblank_rearm_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::HBlank.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_an_hblank_dma_completion_irq_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_hblank_begins_in_the_same_step()
{
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    write_halfword(&mut machine, 0x0200_0050, 0x3C3C);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaDmaChannelId::Dma2.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma2, 0x0200_0050, 0x0300_0050, 1, 0xE000);
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let hblank_post_edge_cycle_count = 3;
    let hblank_dma_rearm_step_outcome = machine
        .step(machine.ppu_controller.cycles_until_next_phase_edge() + hblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(hblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        hblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(hblank_dma_rearm_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(hblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma2.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_an_hblank_dma_completion_irq_when_a_pending_serial_irq_is_cleared_before_hblank_begins_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    write_halfword(&mut machine, 0x0200_0060, 0x4A4A);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaDmaChannelId::Dma1.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0060, 0x0300_0060, 1, 0xE000);
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let hblank_post_edge_cycle_count = 3;
    let hblank_dma_rearm_step_outcome = machine
        .step(machine.ppu_controller.cycles_until_next_phase_edge() + hblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(hblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        hblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    assert_eq!(hblank_dma_rearm_step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(hblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_a_vblank_irq_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_vblank_begins_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0008)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let vblank_post_edge_cycle_count = 3;
    let vblank_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + vblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(vblank_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        vblank_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_a_vblank_irq_when_a_pending_serial_irq_is_cleared_before_vblank_begins_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0008)?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let vblank_post_edge_cycle_count = 3;
    let vblank_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + vblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(vblank_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        vblank_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_a_vblank_dma_completion_irq_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_vblank_begins_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    write_halfword(&mut machine, 0x0200_0070, 0x5B5B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0070, 0x0300_0070, 1, 0xD000);
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let vblank_post_edge_cycle_count = 3;
    let vblank_dma_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + vblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(vblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(vblank_dma_rearm_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(vblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_a_vblank_dma_completion_irq_when_a_pending_serial_irq_is_cleared_before_vblank_begins_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    write_halfword(&mut machine, 0x0200_0070, 0x5B5B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0070, 0x0300_0070, 1, 0xD000);
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let vblank_post_edge_cycle_count = 3;
    let vblank_dma_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + vblank_post_edge_cycle_count)
        .unwrap();

    assert_eq!(vblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(vblank_dma_rearm_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(vblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_a_vcounter_irq_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_a_vcounter_match_arrives_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::VCounter.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0120)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let vcounter_post_edge_cycle_count = 3;
    let vcounter_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT - 9) + vcounter_post_edge_cycle_count)
        .unwrap();

    assert_eq!(vcounter_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        vcounter_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_a_vcounter_irq_when_a_pending_serial_irq_is_cleared_before_a_vcounter_match_arrives_in_the_same_step() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::VCounter.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0120)?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let vcounter_post_edge_cycle_count = 3;
    let vcounter_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT - 9) + vcounter_post_edge_cycle_count)
        .unwrap();

    assert_eq!(vcounter_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        vcounter_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_simultaneous_vblank_and_vcounter_irqs_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_the_shared_scanline_edge_arrives_in_the_same_step()
 {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let simultaneous_ppu_post_edge_cycle_count = 3;
    let simultaneous_ppu_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + simultaneous_ppu_post_edge_cycle_count)
        .unwrap();

    assert_eq!(simultaneous_ppu_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        simultaneous_ppu_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        simultaneous_ppu_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_simultaneous_vblank_and_vcounter_irqs_when_a_pending_serial_irq_is_cleared_before_the_shared_scanline_edge_arrives_in_the_same_step()
 {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let simultaneous_ppu_post_edge_cycle_count = 3;
    let simultaneous_ppu_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + simultaneous_ppu_post_edge_cycle_count)
        .unwrap();

    assert_eq!(simultaneous_ppu_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        simultaneous_ppu_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        simultaneous_ppu_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_simultaneous_vblank_vcounter_and_vblank_dma_completion_irqs_when_a_pending_game_pak_irq_with_configured_delay_is_cleared_before_the_shared_scanline_edge_arrives_in_the_same_step()
 {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    write_halfword(&mut machine, 0x0200_0080, 0x6C6C);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::GamePak.bit_mask()
                    | GbaInterruptKind::VBlank.bit_mask()
                    | GbaInterruptKind::VCounter.bit_mask()
                    | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0080, 0x0300_0080, 1, 0xD000);
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    let simultaneous_vblank_dma_post_edge_cycle_count = 3;
    let simultaneous_vblank_dma_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + simultaneous_vblank_dma_post_edge_cycle_count)
        .unwrap();

    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask()
            );
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
fn halted_machine_rearms_with_simultaneous_vblank_vcounter_and_vblank_dma_completion_irqs_when_a_pending_serial_irq_is_cleared_before_the_shared_scanline_edge_arrives_in_the_same_step()
 {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    write_halfword(&mut machine, 0x0200_0090, 0x7D7D);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask()
                    | GbaInterruptKind::VBlank.bit_mask()
                    | GbaInterruptKind::VCounter.bit_mask()
                    | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0090, 0x0300_0090, 1, 0xD000);
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Serial.bit_mask());

    let simultaneous_vblank_dma_post_edge_cycle_count = 3;
    let simultaneous_vblank_dma_rearm_step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) - 9 + simultaneous_vblank_dma_post_edge_cycle_count)
        .unwrap();

    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        1
    );
    assert_eq!(
        simultaneous_vblank_dma_rearm_step_outcome
            .ppu_step_outcome()
            .vcounter_match_count(),
        1
    );
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(simultaneous_vblank_dma_rearm_step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaDmaChannelId::Dma0.interrupt_kind().bit_mask()
            );
            Ok(())
        })
        .unwrap();

    let irq_entry_step_outcome = machine.step(4).unwrap();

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
