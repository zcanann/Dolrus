use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialTransferCompletion};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{GBA_IO_START_ADDRESS, configure_dma_registers, initialize_arm7tdmi_instruction_execution, write_word};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;
const GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS: u32 = 0x0E00_FFB0;
const GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS: u32 = 0x0E00_FFB1;
const GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS: u32 = 0x0E00_FFB2;
const POST_EVENT_EDGE_CYCLE_COUNT: u32 = 3;

#[test]
fn preexisting_pending_irqs_wait_for_the_machine_delivery_delay_before_entering_the_irq_vector() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    let program_instruction_address = 0x0200_0100;
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&0xE3A0_0077u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(1).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        program_instruction_address + 12
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let mut irq_vector_step_count = 1;
    loop {
        let step_outcome = machine.step(1).unwrap();
        irq_vector_step_count += 1;
        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }
        break;
    }

    assert!(irq_vector_step_count > 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x77);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        program_instruction_address + 12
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
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
}

#[test]
fn timer_irqs_raised_during_one_machine_step_wait_for_the_delivery_delay_before_entering_the_irq_vector() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    let program_instruction_address = 0x0200_0200;
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&0xE3A0_2033u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    write_word(&mut machine, program_instruction_address, 0xE3A0_4004);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_5005);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x00C0)
        })
        .unwrap();

    let first_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    let mut delayed_mainline_step_outcome = None;
    for _step_index in 0..16 {
        let step_outcome = machine.step(1).unwrap();
        if step_outcome.executed_arm7tdmi_instruction_count() != 0 {
            delayed_mainline_step_outcome = Some(step_outcome);
            break;
        }
    }
    let delayed_mainline_step_outcome = delayed_mainline_step_outcome
        .expect("expected the next executed instruction to remain on the mainline while the IRQ delivery delay was still counting down");

    assert_eq!(delayed_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );

    let mut irq_vector_step_outcome = None;
    for _step_index in 0..16 {
        let step_outcome = machine.step(1).unwrap();
        if step_outcome.executed_arm7tdmi_instruction_count() != 0 {
            irq_vector_step_outcome = Some(step_outcome);
            break;
        }
    }
    let irq_vector_step_outcome =
        irq_vector_step_outcome.expect("expected a pending timer IRQ to enter the BIOS vector once the delayed delivery window elapsed");

    assert_eq!(irq_vector_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x33);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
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
fn timer_irqs_consume_cycles_that_remain_after_the_overflow_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x00C1)
        })
        .unwrap();

    let step_outcome = machine.step(64 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert_eq!(
        step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        1
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn disabling_an_enabled_interrupt_during_the_delivery_delay_cancels_and_rearms_the_pending_irq_countdown() {
    let program_instruction_address = 0x0200_0300;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(2);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0)?;
            Ok(())
        })
        .unwrap();

    let disabled_interrupt_step_outcome = machine.step(1).unwrap();

    assert_eq!(disabled_interrupt_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        program_instruction_address + 12
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let _rearmed_interrupt_step_outcome = machine.step(1).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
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
fn clearing_and_re_requesting_if_after_a_no_pending_step_restarts_the_irq_delivery_delay() {
    let program_instruction_address = 0x0200_0400;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(2);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let cleared_interrupt_step_outcome = machine.step(1).unwrap();

    assert_eq!(cleared_interrupt_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        program_instruction_address + 12
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let _re_requested_interrupt_step_outcome = machine.step(1).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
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
fn cpu_ime_writes_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
}

#[test]
fn cpu_if_writes_cancel_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(2);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_key_control_writes_rearm_a_pending_keypad_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    assert!(!machine.press_key(GbaKey::A).unwrap());
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x4000 | u32::from(GbaKey::A.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Keypad.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn serial_completion_requests_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    assert!(
        machine
            .finish_serial_transfer(GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 }, None,)
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn joybus_serial_commands_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0xC000).unwrap();
    assert_eq!(machine.write_serial_joybus_control(0x0040).unwrap(), 0x0040);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    assert!(
        machine
            .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
            .unwrap()
            .interrupt_requested()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn game_pak_interrupt_requests_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.request_game_pak_interrupt().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn enabling_e_reader_scan_requests_a_game_pak_irq_through_the_cartridge_seam_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn advancing_an_e_reader_scanline_requests_a_game_pak_irq_through_the_cartridge_seam_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scanline_advance_uses_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 4))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scanline_advance_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn host_e_reader_scanline_advance_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scanline_advance_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_e_reader_scan_enable_uses_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 4))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scan_enable_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn host_e_reader_scan_enable_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_timer_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_survives_timer_irq_service_until_the_timer_request_is_cleared() {
    let program_instruction_address = 0x0200_0500;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn clearing_if_before_enabling_ie_discards_a_deferred_led_scaled_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_timer_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_irq_delay_survives_timer_irq_service_until_the_timer_request_is_cleared() {
    let program_instruction_address = 0x0200_0600;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_use_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn serial_completion_irqs_can_consume_cycles_that_remain_after_a_local_transfer_reaches_ready_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    assert_eq!(machine.write_serial_normal_32_data(0x5566_7788).unwrap(), 0x5566_7788);
    assert_eq!(machine.write_serial_control(0x5082).unwrap(), 0x5086);

    let step_outcome = machine.step(256 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert!(step_outcome.serial_step_outcome().transfer_ready_to_finish());
    assert_eq!(
        step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(POST_EVENT_EDGE_CYCLE_COUNT)
    );
    assert!(
        machine
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Normal32 { received_value: 0x1122_3344 },
                step_outcome
                    .serial_step_outcome()
                    .transfer_ready_post_event_cycle_count(),
            )
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

fn provision_e_reader_test_cartridge(machine: &mut GbaMachine) {
    machine
        .load_cartridge_rom_bytes(&build_test_e_reader_cartridge_rom())
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
}

fn build_test_e_reader_cartridge_rom() -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; 0x0002_0000];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"E-READER\0\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"PSAE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_test_cartridge_header_checksum(&rom_bytes);
    rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");

    rom_bytes
}

fn compute_test_cartridge_header_checksum(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

fn step_until_irq_is_serviced(machine: &mut GbaMachine) {
    for _step_index in 0..16 {
        machine.step(1).unwrap();
        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            == ArmPrivilegeMode::Irq
        {
            return;
        }
    }

    panic!("expected the machine to service the pending IRQ within the bounded step budget");
}

#[test]
fn multiplayer_serial_completion_irqs_can_consume_cycles_that_remain_after_link_completion() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_multiplayer_send_data(0x5566).unwrap();
    machine.write_serial_control(0x6080).unwrap();

    assert!(
        machine
            .finish_serial_transfer(
                GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0x4444],
                },
                Some(POST_EVENT_EDGE_CYCLE_COUNT),
            )
            .unwrap()
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn audio_dma_completion_irqs_consume_cycles_that_remain_after_the_timer_trigger_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_0080, 0x1122_3344);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0080, 0x0400_00A0, 1, 0xF640);

    let step_outcome = machine.step(1 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.special_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn audio_dma_completion_irqs_consume_cycles_that_remain_after_a_later_timer_trigger_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, 0x0200_00A0, 0x1122_3344);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0807_0605)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0C0B_0A09)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x100F_0E0D)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_00A0, 0x0400_00A0, 1, 0xF640);

    let step_outcome = machine.step(5).unwrap();

    assert_eq!(step_outcome.special_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 4);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn simultaneous_audio_dma_completion_irqs_consume_cycles_that_remain_after_the_earliest_dual_channel_trigger_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    let enabled_interrupts = GbaDmaChannelId::Dma1.interrupt_kind().bit_mask() | GbaDmaChannelId::Dma2.interrupt_kind().bit_mask();
    let channel_a_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelA.fifo_register_offsets().0);
    let channel_b_destination_address = GBA_IO_START_ADDRESS + u32::from(GbaAudioDirectSoundChannelId::ChannelB.fifo_register_offsets().0);

    write_word(&mut machine, 0x0200_00C0, 0x1111_1111);
    write_word(&mut machine, 0x0200_00C4, 0x1212_1212);
    write_word(&mut machine, 0x0200_00C8, 0x1313_1313);
    write_word(&mut machine, 0x0200_00CC, 0x1414_1414);
    write_word(&mut machine, 0x0200_0100, 0x5151_5151);
    write_word(&mut machine, 0x0200_0104, 0x5252_5252);
    write_word(&mut machine, 0x0200_0108, 0x5353_5353);
    write_word(&mut machine, 0x0200_010C, 0x5454_5454);

    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupts)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .audio_controller
                .write_enable_control(register_bank, 0x0080)?;
            machine
                .audio_controller
                .write_direct_sound_control(register_bank, 0x4000)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x4443_4241)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x4847_4645)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x4C4B_4A49)?;
            machine
                .audio_controller
                .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelB, 0x504F_4E4D)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x0080)?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer1, 0x0080)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_00C0, channel_a_destination_address, 1, 0xF640);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma2, 0x0200_0100, channel_b_destination_address, 1, 0xF640);

    let step_outcome = machine.step(5).unwrap();
    let channel_a_summary = step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);
    let channel_b_summary = step_outcome
        .audio_step_outcome()
        .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelB);

    assert_eq!(channel_a_summary.sample_count(), 5);
    assert_eq!(channel_a_summary.first_dma_refill_post_trigger_cycle_count(), Some(4));
    assert!(channel_a_summary.dma_refill_requested());
    assert_eq!(channel_b_summary.sample_count(), 2);
    assert_eq!(channel_b_summary.first_dma_refill_post_trigger_cycle_count(), Some(1));
    assert!(channel_b_summary.dma_refill_requested());
    assert!(step_outcome.audio_step_outcome().any_dma_refill_requested());
    assert_eq!(step_outcome.special_dma_activation_count(), 2);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 8);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), enabled_interrupts);
            Ok(())
        })
        .unwrap();
}
