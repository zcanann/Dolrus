use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};
use emulation_gba_timers::GbaTimerId;

use super::super::GbaMachine;
use super::machine_test_support::{initialize_arm7tdmi_instruction_execution, write_word};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;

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
