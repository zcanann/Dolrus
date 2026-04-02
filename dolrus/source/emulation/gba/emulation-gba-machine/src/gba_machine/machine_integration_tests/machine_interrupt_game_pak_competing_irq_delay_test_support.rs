use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::{GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution, write_word};
use super::{GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, provision_e_reader_test_cartridge, step_until_irq_is_serviced};

type ConfigureActiveIrq = fn(&mut GbaMachine, u16);

const ACTIVE_IRQ_DELAY_CYCLES: u32 = 3;
const DEFAULT_LED_LOW_VALUE: u8 = 6;
const DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 19;
const POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 7;
const TEST_PROGRAM_ADDRESS: u32 = 0x0200_0500;

pub(super) fn assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    write_interrupt_enable_mask(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(super) fn assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(super) fn assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(super) fn assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    write_interrupt_enable_mask(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq_through_cpu(&mut machine, Some(active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask()));

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq_through_cpu(&mut machine, None);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq_through_cpu(&mut machine, None);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
        active_interrupt_kind,
        configure_active_irq,
        DEFAULT_LED_LOW_VALUE,
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, led_low_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq_through_cpu(&mut machine, Some(active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask()));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    clear_interrupt_request(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

fn configure_led_scaled_game_pak_delay(
    machine: &mut GbaMachine,
    led_low_value: u8,
) {
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, u32::from(led_low_value)))
        .unwrap();
}

fn prepare_instruction_execution(machine: &mut GbaMachine) {
    write_word(machine, TEST_PROGRAM_ADDRESS, 0xE3A0_1001);
    write_word(machine, TEST_PROGRAM_ADDRESS + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(machine, TEST_PROGRAM_ADDRESS);
}

fn request_game_pak_irq_through_cpu(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: Option<u16>,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;

            if let Some(enabled_interrupt_mask) = enabled_interrupt_mask {
                memory.store(
                    GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    u32::from(enabled_interrupt_mask),
                )?;
            }

            Ok(())
        })
        .unwrap();
}

fn clear_interrupt_request(
    machine: &mut GbaMachine,
    active_interrupt_kind: GbaInterruptKind,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(active_interrupt_kind.bit_mask()),
            )
        })
        .unwrap();
}

fn write_interrupt_enable_mask(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(enabled_interrupt_mask),
            )
        })
        .unwrap();
}

fn write_master_interrupt_enable(
    machine: &mut GbaMachine,
    master_interrupt_enable: u16,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(master_interrupt_enable),
            )
        })
        .unwrap();
}
