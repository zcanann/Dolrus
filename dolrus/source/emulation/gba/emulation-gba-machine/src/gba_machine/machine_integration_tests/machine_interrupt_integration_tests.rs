use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution, read_halfword, write_word};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;
const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;
const GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;
const POST_EVENT_EDGE_CYCLE_COUNT: u32 = 3;

#[path = "machine_interrupt_integration_tests/machine_interrupt_audio_dma_irq_delay_integration_tests.rs"]
mod machine_interrupt_audio_dma_irq_delay_integration_tests;
#[path = "machine_interrupt_game_pak_integration_tests.rs"]
mod machine_interrupt_game_pak_integration_tests;
#[path = "machine_interrupt_integration_tests/machine_interrupt_serial_irq_delay_integration_tests.rs"]
mod machine_interrupt_serial_irq_delay_integration_tests;

#[test]
fn pending_irqs_without_a_loaded_bios_dispatch_through_the_hle_irq_trampoline_handler_pointer() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1111_1111)?;
            register_file.write_register(1, 0x2222_2222)?;
            register_file.write_register(2, 0x3333_3333)?;
            register_file.write_register(3, 0x4444_4444)?;
            register_file.write_register(4, 0x0000_0000)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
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

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut execution_history = Vec::new();
    let mut returned_to_mainline = false;
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            machine.arm7tdmi_register_file().read_register(4).unwrap(),
            machine.arm7tdmi_register_file().read_register(6).unwrap(),
        ));
        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }
        if machine.arm7tdmi_register_file().read_register(6).unwrap() == 6 {
            returned_to_mainline = true;
            break;
        }
    }

    assert!(returned_to_mainline, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x3333_3333);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x4444_4444);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x0000_0044);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        MAINLINE_INSTRUCTION_ADDRESS + 20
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
fn servicing_pending_irqs_without_a_loaded_bios_records_the_acknowledged_irq_bits_for_intr_wait() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let step_outcome = machine.step(1).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask()
    );
}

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
fn cpu_if_writes_do_not_arm_a_pending_irq_delivery_delay_until_ime_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            machine
                .timer_controller
                .write_control(register_bank, GbaTimerId::Timer0, 0x00C1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    let step_outcome = machine.step(64 + POST_EVENT_EDGE_CYCLE_COUNT).unwrap();

    assert_eq!(
        step_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        1
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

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
