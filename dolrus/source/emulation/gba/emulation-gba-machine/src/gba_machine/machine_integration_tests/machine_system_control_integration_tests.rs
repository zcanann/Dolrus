#[path = "machine_system_control_test_support.rs"]
mod machine_system_control_test_support;

use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET};
use emulation_gba_timers::GbaTimerId;

use self::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, ARM_OPCODE_MOV_R3_IMMEDIATE_0X11, ARM_OPCODE_STRB_R0_TO_R1, ARM_OPCODE_STRB_R0_TO_R2,
    CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES, CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, GBA_BIOS_BYTE_COUNT,
    GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS, GBA_IRQ_VECTOR_ADDRESS, arm_configured_game_pak_interrupt, arm_game_pak_wake_interrupt,
    arm_keypad_wake_interrupt, arm_serial_joybus_receive_interrupt, arm_serial_wake_interrupt, arm_timer0_interrupt,
    assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown,
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown,
    assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown, assert_pending_interrupt_state_when_ime_is_clear,
    assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown,
    assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown,
    assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown, build_bios_halt_request_machine,
    build_bios_stop_request_machine, clear_interrupt_request, clear_master_interrupt_enable, enter_stop_state, rearm_keypad_wake_interrupt,
    rearm_serial_joybus_receive_interrupt,
};
use super::super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, configure_dma_registers, initialize_arm7tdmi_instruction_execution,
    step_machine_until_executed_arm7tdmi_instruction_count, write_halfword, write_word,
};

#[test]
fn halted_machine_resumes_mainline_execution_when_an_enabled_interrupt_is_pending_but_ime_is_clear() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X11.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())
        })
        .unwrap();

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_000C
    );

    let halted_step_outcome = machine.step(8).unwrap();

    assert_eq!(halted_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0010
    );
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
fn halted_machine_enters_the_irq_vector_when_a_pending_interrupt_is_serviceable() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X33.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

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
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0000_000C
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0024
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
}

#[test]
fn halted_machine_preserves_the_configured_game_pak_irq_delay_before_entering_the_irq_vector() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X33.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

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

#[test]
fn halted_machine_resumes_mainline_execution_when_a_pending_timer_irq_loses_ime_during_the_delivery_countdown() {
    assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_timer0_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn halted_machine_resumes_mainline_execution_when_a_pending_game_pak_irq_with_configured_delay_loses_ime_during_the_delivery_countdown() {
    assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn halted_machine_stays_in_low_power_when_a_pending_timer_irq_loses_ie_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_timer0_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_when_a_pending_game_pak_irq_with_configured_delay_loses_ie_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_when_a_pending_timer_irq_loses_if_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_timer0_interrupt,
        arm_timer0_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_when_a_pending_game_pak_irq_with_configured_delay_loses_if_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_with_a_configured_game_pak_irq_when_a_pending_timer_irq_loses_if_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_timer0_interrupt,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_with_a_pending_timer_irq_when_a_pending_game_pak_irq_with_configured_delay_loses_if_during_the_delivery_countdown()
 {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_configured_game_pak_interrupt,
        arm_timer0_interrupt,
    );
}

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
fn bios_execution_can_clear_the_post_boot_flag() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X11.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 0);
            Ok(())
        })
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
}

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

#[test]
fn non_bios_execution_cannot_write_system_control_registers_or_enter_halt() {
    let program_instruction_address = 0x0200_0300;
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, program_instruction_address, ARM_OPCODE_STRB_R0_TO_R1);
    write_word(&mut machine, program_instruction_address + 4, ARM_OPCODE_STRB_R0_TO_R2);
    write_word(&mut machine, program_instruction_address + 8, ARM_OPCODE_MOV_R3_IMMEDIATE_0X11);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
            register_file.write_register(2, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 1);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x0001);
            Ok(())
        })
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 1);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x0001);
            Ok(())
        })
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x11);
}
