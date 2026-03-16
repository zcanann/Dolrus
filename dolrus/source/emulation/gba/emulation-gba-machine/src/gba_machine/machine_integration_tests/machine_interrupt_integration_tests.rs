use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_audio::GbaAudioDirectSoundChannelId;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET};
use emulation_gba_serial::GbaSerialTransferCompletion;
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, GBA_PPU_HDRAW_CYCLE_COUNT, GBA_PPU_SCANLINE_CYCLE_COUNT, configure_dma_registers, initialize_arm7tdmi_instruction_execution,
    write_halfword, write_word,
};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;
const POST_HBLANK_EDGE_CYCLE_COUNT: u32 = 3;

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

    let step_outcome = machine.step(64 + POST_HBLANK_EDGE_CYCLE_COUNT).unwrap();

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

    let step_outcome = machine.step(256 + POST_HBLANK_EDGE_CYCLE_COUNT).unwrap();

    assert!(step_outcome.serial_step_outcome().transfer_ready_to_finish());
    assert_eq!(
        step_outcome
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(POST_HBLANK_EDGE_CYCLE_COUNT)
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
                Some(POST_HBLANK_EDGE_CYCLE_COUNT),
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
fn hblank_irqs_rearm_a_pending_irq_delivery_delay_before_machine_step_returns() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::HBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0010)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::HBlank.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn hblank_irqs_consume_cycles_that_remain_after_the_phase_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::HBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0010)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine
        .step(GBA_PPU_HDRAW_CYCLE_COUNT + POST_HBLANK_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::HBlank.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn vcounter_irqs_consume_cycles_that_remain_after_the_scanline_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VCounter.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0x0120)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine
        .step(GBA_PPU_SCANLINE_CYCLE_COUNT + POST_HBLANK_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn simultaneous_vblank_and_vcounter_irqs_consume_cycles_that_remain_after_the_scanline_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) + POST_HBLANK_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 1);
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
}

#[test]
fn hblank_dma_completion_irqs_rearm_a_pending_irq_delivery_delay_before_machine_step_returns() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0060, 0x4A4A);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0060, 0x0300_0060, 1, 0xE000);

    let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn hblank_dma_completion_irqs_consume_cycles_that_remain_after_the_trigger_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0060, 0x4A4A);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma1.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0060, 0x0300_0060, 1, 0xE000);

    let step_outcome = machine
        .step(GBA_PPU_HDRAW_CYCLE_COUNT + POST_HBLANK_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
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
fn vblank_dma_completion_irqs_rearm_a_pending_irq_delivery_delay_before_machine_step_returns() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0070, 0x5B5B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0070, 0x0300_0070, 1, 0xD000);

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn vblank_dma_completion_irqs_consume_cycles_that_remain_after_the_trigger_edge_within_one_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0070, 0x5B5B);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma0, 0x0200_0070, 0x0300_0070, 1, 0xD000);

    let step_outcome = machine
        .step((GBA_PPU_SCANLINE_CYCLE_COUNT * 160) + POST_HBLANK_EDGE_CYCLE_COUNT)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.vblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaDmaChannelId::Dma0.interrupt_kind().bit_mask());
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

    let step_outcome = machine.step(1 + POST_HBLANK_EDGE_CYCLE_COUNT).unwrap();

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
