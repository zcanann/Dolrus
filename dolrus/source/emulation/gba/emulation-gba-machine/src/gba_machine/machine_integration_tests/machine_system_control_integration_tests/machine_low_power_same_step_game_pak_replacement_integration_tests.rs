use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET};

use super::super::machine_test_support::{
    GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution, step_machine_until_executed_arm7tdmi_instruction_count,
};
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R0_IMMEDIATE_0X80, ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, ARM_OPCODE_STRB_R0_TO_R1,
    CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, GBA_BIOS_BYTE_COUNT, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS, GBA_IRQ_VECTOR_ADDRESS,
    arm_keypad_wake_interrupt, arm_timer0_interrupt, assert_interrupt_request_is_clear_when_cpu_irq_is_masked,
    assert_interrupt_request_is_clear_when_ime_is_clear, assert_irq_entry_after_ime_is_reenabled_via_cpu_store,
    assert_pending_interrupt_state_when_cpu_irq_is_masked, assert_pending_interrupt_state_when_ime_is_clear, assert_pending_interrupt_state_when_requested,
    clear_interrupt_request_via_cpu_store, clear_master_interrupt_enable, enter_stop_state, mask_cpu_interrupts, unmask_cpu_interrupts,
};
use crate::GbaMachine;

const ARM_OPCODE_MOV_R0_IMMEDIATE_0X00: u32 = 0xE3A0_0000;
const ARM_OPCODE_STRB_R0_TO_R3: u32 = 0xE5C3_0000;
const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
const HALT_SAME_STEP_CPU_GAME_PAK_REQUEST_CYCLE_COUNT: u32 = 8;
const PENDING_CONFIGURED_GAME_PAK_DELAY_CYCLE_COUNT: u32 = CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 7;
const CPU_LED_LOW_VALUE: u8 = 5;
const GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS: u32 = 0x0E00_FFB0;
const GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS: u32 = 0x0E00_FFB1;
const GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS: u32 = 0x0E00_FFB2;
const STOP_SAME_STEP_CPU_GAME_PAK_REQUEST_CYCLE_COUNT: u32 = 10;

fn build_halt_same_step_game_pak_replacement_machine() -> GbaMachine {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X11.to_le_bytes());
    bios_bytes[0x0008..0x000C].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R3.to_le_bytes());
    bios_bytes[0x000C..0x0010].copy_from_slice(&ARM_OPCODE_BRANCH_TO_SELF.to_le_bytes());
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X33.to_le_bytes());

    build_same_step_game_pak_replacement_machine(&bios_bytes)
}

fn build_stop_same_step_game_pak_replacement_machine() -> GbaMachine {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_MOV_R0_IMMEDIATE_0X80.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0008..0x000C].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X11.to_le_bytes());
    bios_bytes[0x000C..0x0010].copy_from_slice(&ARM_OPCODE_MOV_R0_IMMEDIATE_0X00.to_le_bytes());
    bios_bytes[0x0010..0x0014].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R3.to_le_bytes());
    bios_bytes[0x0014..0x0018].copy_from_slice(&ARM_OPCODE_BRANCH_TO_SELF.to_le_bytes());
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X33.to_le_bytes());

    build_same_step_game_pak_replacement_machine(&bios_bytes)
}

fn build_same_step_game_pak_replacement_machine(bios_bytes: &[u8; GBA_BIOS_BYTE_COUNT]) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(bios_bytes).unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    prepare_cpu_scanline_advance_request(&mut machine);
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET))?;
            register_file.write_register(3, GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();

    machine
}

fn enable_game_pak_interrupt_preserving_current_ime(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask()))
        .unwrap();
}

fn provision_e_reader_test_cartridge(machine: &mut GbaMachine) {
    machine
        .load_cartridge_rom_bytes(&build_test_e_reader_cartridge_rom())
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
}

fn configure_led_scaled_game_pak_delay(
    machine: &mut GbaMachine,
    led_low_value: u8,
) {
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, u32::from(led_low_value)))
        .unwrap();
}

fn prepare_cpu_scanline_advance_request(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();
    clear_interrupt_request_via_cpu_store(machine, GbaInterruptKind::GamePak.bit_mask());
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

fn assert_game_pak_irq_entry_after_cpu_irq_is_unmasked(
    machine: &mut GbaMachine,
    expected_rearmed_irq_delay_remaining_cycles: u32,
) {
    unmask_cpu_interrupts(machine);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert!(rearmed_step_outcome.executed_arm7tdmi_instruction_count() <= 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_rearmed_irq_delay_remaining_cycles)
    );
    assert_pending_interrupt_state_when_requested(machine, GbaInterruptKind::GamePak.bit_mask());

    let irq_entry_step_outcome = machine
        .step(expected_rearmed_irq_delay_remaining_cycles)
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
fn halted_machine_latches_a_same_step_configured_game_pak_irq_after_a_stale_timer0_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake() {
    let mut machine = build_halt_same_step_game_pak_replacement_machine();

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

    enable_game_pak_interrupt_preserving_current_ime(&mut machine);

    let same_step_game_pak_replacement_step_outcome = machine
        .step(HALT_SAME_STEP_CPU_GAME_PAK_REQUEST_CYCLE_COUNT)
        .unwrap();

    assert!(same_step_game_pak_replacement_step_outcome.executed_arm7tdmi_instruction_count() >= 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(PENDING_CONFIGURED_GAME_PAK_DELAY_CYCLE_COUNT)
    );
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, GbaInterruptKind::GamePak.bit_mask());

    assert_game_pak_irq_entry_after_cpu_irq_is_unmasked(&mut machine, CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1);
}

#[test]
fn halted_machine_latches_a_same_step_configured_game_pak_irq_after_a_stale_timer0_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
    let mut machine = build_halt_same_step_game_pak_replacement_machine();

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

    enable_game_pak_interrupt_preserving_current_ime(&mut machine);

    let same_step_game_pak_replacement_step_outcome = machine
        .step(HALT_SAME_STEP_CPU_GAME_PAK_REQUEST_CYCLE_COUNT)
        .unwrap();

    assert!(same_step_game_pak_replacement_step_outcome.executed_arm7tdmi_instruction_count() >= 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(PENDING_CONFIGURED_GAME_PAK_DELAY_CYCLE_COUNT)
    );
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, GbaInterruptKind::GamePak.bit_mask(), CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT);
}

#[test]
fn stopped_machine_latches_a_same_step_configured_game_pak_irq_after_a_stale_keypad_wake_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
{
    let mut machine = build_stop_same_step_game_pak_replacement_machine();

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

    enable_game_pak_interrupt_preserving_current_ime(&mut machine);

    let same_step_game_pak_replacement_step_outcome = machine
        .step(STOP_SAME_STEP_CPU_GAME_PAK_REQUEST_CYCLE_COUNT)
        .unwrap();

    assert!(same_step_game_pak_replacement_step_outcome.executed_arm7tdmi_instruction_count() >= 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(PENDING_CONFIGURED_GAME_PAK_DELAY_CYCLE_COUNT)
    );
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, GbaInterruptKind::GamePak.bit_mask());

    assert_game_pak_irq_entry_after_cpu_irq_is_unmasked(&mut machine, CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1);
}

#[test]
fn stopped_machine_latches_a_same_step_configured_game_pak_irq_after_a_stale_keypad_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
    let mut machine = build_stop_same_step_game_pak_replacement_machine();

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

    enable_game_pak_interrupt_preserving_current_ime(&mut machine);

    let same_step_game_pak_replacement_step_outcome = machine
        .step(STOP_SAME_STEP_CPU_GAME_PAK_REQUEST_CYCLE_COUNT)
        .unwrap();

    assert!(same_step_game_pak_replacement_step_outcome.executed_arm7tdmi_instruction_count() >= 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(PENDING_CONFIGURED_GAME_PAK_DELAY_CYCLE_COUNT)
    );
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, GbaInterruptKind::GamePak.bit_mask(), CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT);
}
