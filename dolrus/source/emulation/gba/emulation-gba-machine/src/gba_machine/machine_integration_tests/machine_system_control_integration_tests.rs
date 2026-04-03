use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET,
};
use emulation_gba_serial::GbaSerialJoybusCommand;
use emulation_gba_timers::GbaTimerId;

use super::super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, initialize_arm7tdmi_instruction_execution,
    step_machine_until_executed_arm7tdmi_instruction_count, write_word,
};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS: u32 = 0x0000_0000;
const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;
const ARM_OPCODE_MOV_R0_IMMEDIATE_0X80: u32 = 0xE3A0_0080;
const ARM_OPCODE_STRB_R0_TO_R1: u32 = 0xE5C1_0000;
const ARM_OPCODE_STRB_R0_TO_R2: u32 = 0xE5C2_0000;
const ARM_OPCODE_MOV_R2_IMMEDIATE_0X11: u32 = 0xE3A0_2011;
const ARM_OPCODE_MOV_R2_IMMEDIATE_0X33: u32 = 0xE3A0_2033;
const ARM_OPCODE_MOV_R3_IMMEDIATE_0X11: u32 = 0xE3A0_3011;
const CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT: u32 = 17;
const CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES: u32 = CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 7;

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

fn build_bios_stop_request_machine(
    post_stop_instruction: u32,
    irq_vector_instruction: Option<u32>,
) -> GbaMachine {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_MOV_R0_IMMEDIATE_0X80.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0008..0x000C].copy_from_slice(&post_stop_instruction.to_le_bytes());
    if let Some(irq_vector_instruction) = irq_vector_instruction {
        bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&irq_vector_instruction.to_le_bytes());
    }

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET)))
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();
    machine
}

fn build_bios_halt_request_machine(
    post_halt_instruction: u32,
    irq_vector_instruction: Option<u32>,
) -> GbaMachine {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&post_halt_instruction.to_le_bytes());
    if let Some(irq_vector_instruction) = irq_vector_instruction {
        bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&irq_vector_instruction.to_le_bytes());
    }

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
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();
    machine
}

fn enter_stop_state(machine: &mut GbaMachine) {
    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(machine, 2);

    assert_eq!(executed_instruction_count, 2);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
}

fn assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown(
    machine: &mut GbaMachine,
    pending_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_first_step: u32,
    arm_pending_interrupt: impl FnOnce(&mut GbaMachine),
    make_interrupt_non_serviceable: impl FnOnce(&mut GbaMachine),
    assert_register_bank_state: impl FnOnce(&GbaMachine, u16),
) {
    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    arm_pending_interrupt(machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_first_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    make_interrupt_non_serviceable(machine);

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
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
    assert_register_bank_state(machine, pending_interrupt_mask);
}

fn assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown(
    machine: &mut GbaMachine,
    wake_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_first_step: u32,
    arm_wake_interrupt: impl FnOnce(&mut GbaMachine),
    make_interrupt_non_serviceable: impl FnOnce(&mut GbaMachine),
    assert_register_bank_state: impl FnOnce(&GbaMachine, u16),
) {
    enter_stop_state(machine);
    arm_wake_interrupt(machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_first_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    make_interrupt_non_serviceable(machine);

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0014
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_register_bank_state(machine, wake_interrupt_mask);
}

fn clear_master_interrupt_enable(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))
        .unwrap();
}

fn clear_interrupt_enable(
    machine: &mut GbaMachine,
    interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            let retained_interrupt_enable = register_bank.interrupt_enable() & !interrupt_mask;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), retained_interrupt_enable)
        })
        .unwrap();
}

fn restore_interrupt_enable(
    machine: &mut GbaMachine,
    interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            let restored_interrupt_enable = register_bank.interrupt_enable() | interrupt_mask;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), restored_interrupt_enable)
        })
        .unwrap();
}

fn clear_interrupt_request(
    machine: &mut GbaMachine,
    interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), interrupt_mask))
        .unwrap();
}

fn assert_pending_interrupt_state_when_ime_is_clear(
    machine: &GbaMachine,
    pending_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            assert_eq!(register_bank.interrupt_enable(), pending_interrupt_mask);
            assert_eq!(register_bank.interrupt_request(), pending_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

fn assert_pending_interrupt_state_when_request_is_clear(
    machine: &GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & enabled_interrupt_mask, enabled_interrupt_mask);
            assert_eq!(register_bank.interrupt_request() & enabled_interrupt_mask, 0);
            Ok(())
        })
        .unwrap();
}

fn assert_pending_interrupt_state_when_requested(
    machine: &GbaMachine,
    pending_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & pending_interrupt_mask, pending_interrupt_mask);
            assert_eq!(register_bank.interrupt_request() & pending_interrupt_mask, pending_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

fn assert_pending_interrupt_state_when_ie_is_clear(
    machine: &GbaMachine,
    pending_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & pending_interrupt_mask, 0);
            assert_eq!(register_bank.interrupt_request(), pending_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

fn assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown(
    machine: &mut GbaMachine,
    pending_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_pending_interrupt: impl FnOnce(&mut GbaMachine),
) {
    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    arm_pending_interrupt(machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_enable(machine, pending_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_ie_is_clear(machine, pending_interrupt_mask);

    restore_interrupt_enable(machine, pending_interrupt_mask);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
}

fn assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
    machine: &mut GbaMachine,
    cleared_interrupt_mask: u16,
    rearmed_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_pending_interrupt: impl FnOnce(&mut GbaMachine),
    rearm_pending_interrupt: impl FnOnce(&mut GbaMachine),
) {
    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    arm_pending_interrupt(machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_request(machine, cleared_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_request_is_clear(machine, cleared_interrupt_mask);

    rearm_pending_interrupt(machine);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_requested(machine, rearmed_interrupt_mask);
}

fn assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown(
    machine: &mut GbaMachine,
    wake_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_wake_interrupt: impl FnOnce(&mut GbaMachine),
) {
    enter_stop_state(machine);
    arm_wake_interrupt(machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_enable(machine, wake_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_ie_is_clear(machine, wake_interrupt_mask);

    restore_interrupt_enable(machine, wake_interrupt_mask);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
}

fn assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
    machine: &mut GbaMachine,
    cleared_wake_interrupt_mask: u16,
    rearmed_wake_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_wake_interrupt: impl FnOnce(&mut GbaMachine),
    rearm_wake_interrupt: impl FnOnce(&mut GbaMachine),
) {
    enter_stop_state(machine);
    arm_wake_interrupt(machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_request(machine, cleared_wake_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_request_is_clear(machine, cleared_wake_interrupt_mask);

    rearm_wake_interrupt(machine);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_requested(machine, rearmed_wake_interrupt_mask);
}

fn arm_keypad_wake_interrupt(machine: &mut GbaMachine) {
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
}

fn arm_timer0_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}

fn arm_serial_wake_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(machine);
}

fn arm_configured_game_pak_interrupt(machine: &mut GbaMachine) {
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
}

fn arm_game_pak_wake_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.request_game_pak_interrupt().unwrap();
}

fn arm_serial_joybus_receive_interrupt(machine: &mut GbaMachine) {
    machine.write_serial_mode_control(0xC000).unwrap();
    assert_eq!(machine.write_serial_joybus_control(0x0040).unwrap(), 0x0040);
    assert!(
        machine
            .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
            .unwrap()
            .interrupt_requested()
    );
}
