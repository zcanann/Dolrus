use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET};

use super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::machine_test_support::{GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, step_machine_until_executed_arm7tdmi_instruction_count};
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES,
    CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, arm_serial_joybus_receive_interrupt, build_bios_stop_request_machine, enter_stop_state,
};

#[test]
fn bios_stop_requests_do_not_latch_the_stop_bit_in_visible_system_control_state() {
    let mut machine = build_bios_stop_request_machine(0, None);

    enter_stop_state(&mut machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 1);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x0001);
            Ok(())
        })
        .unwrap();
}

#[test]
fn stopped_machine_freezes_machine_local_stepping_until_a_valid_wake_interrupt_arrives() {
    let mut machine = build_bios_stop_request_machine(0, None);

    enter_stop_state(&mut machine);

    let stopped_step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT).unwrap();

    assert_eq!(stopped_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(stopped_step_outcome.ppu_step_outcome().hblank_start_count(), 0);
    assert_eq!(stopped_step_outcome.ppu_step_outcome().vblank_entry_count(), 0);
    assert!(!stopped_step_outcome.timer_step_outcome().any_overflowed());
    assert!(!stopped_step_outcome.serial_step_outcome().advanced_transfer());
    assert!(
        !stopped_step_outcome
            .serial_step_outcome()
            .transfer_ready_to_finish()
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
}

#[test]
fn stop_request_does_not_consume_the_rest_of_the_machine_step_budget_after_entering_stop() {
    let mut machine = build_bios_stop_request_machine(0, None);

    let stop_request_step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(stop_request_step_outcome.executed_arm7tdmi_instruction_count(), 2);
    assert_eq!(
        stop_request_step_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        0
    );
    assert_eq!(
        stop_request_step_outcome
            .ppu_step_outcome()
            .vblank_entry_count(),
        0
    );
    assert_eq!(machine.visible_frame().captured_scanline_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
}

#[test]
fn stopped_machine_ignores_non_stop_wake_interrupt_sources() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None);

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let stopped_step_outcome = machine.step(1).unwrap();

    assert_eq!(stopped_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0010
    );
}

#[test]
fn stopped_machine_resumes_mainline_execution_when_a_keypad_wake_interrupt_is_pending_but_ime_is_clear() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None);

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask())?;
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.write_key_control(0x4001).unwrap(), 0x4001);
    assert!(machine.press_key(GbaKey::A).unwrap());

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
}

#[test]
fn stopped_machine_enters_the_irq_vector_when_a_keypad_wake_interrupt_is_serviceable() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.write_key_control(0x4001).unwrap(), 0x4001);
    assert!(machine.press_key(GbaKey::A).unwrap());

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x00);

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    let irq_entry_step_outcome = machine.step(6).unwrap();
    let performance_counters = machine.arm7tdmi_performance_counters();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x00);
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
fn stopped_machine_resumes_mainline_execution_when_a_serial_wake_interrupt_is_pending_but_ime_is_clear() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None);

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
}

#[test]
fn stopped_machine_enters_the_irq_vector_when_a_serial_wake_interrupt_is_serviceable() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(&mut machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x00);

    let irq_entry_step_outcome = machine.step(6).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x00);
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
fn stopped_machine_resumes_mainline_execution_when_a_game_pak_wake_interrupt_is_pending_but_ime_is_clear() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None);

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine.request_game_pak_interrupt().unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
}

#[test]
fn stopped_machine_enters_the_irq_vector_when_a_game_pak_wake_interrupt_is_serviceable() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.request_game_pak_interrupt().unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x00);

    let irq_entry_step_outcome = machine.step(6).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x00);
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
fn stopped_machine_preserves_the_configured_game_pak_irq_delay_before_entering_the_irq_vector() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    enter_stop_state(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    let irq_entry_step_outcome = machine
        .step(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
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
