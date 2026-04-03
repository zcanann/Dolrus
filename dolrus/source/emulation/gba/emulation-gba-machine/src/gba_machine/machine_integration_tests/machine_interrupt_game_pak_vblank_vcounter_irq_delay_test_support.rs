use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::{GBA_PPU_SCANLINE_CYCLE_COUNT, initialize_arm7tdmi_instruction_execution, write_word};
use super::machine_interrupt_game_pak_test_support::step_until_irq_is_serviced;

type BuildGamePakTestMachine = fn() -> GbaMachine;
type ConfigureGamePakIrqDelay = fn(&mut GbaMachine, u8);
type PrepareRequest = fn(&mut GbaMachine);
type RequestGamePakIrq = fn(&mut GbaMachine);
type ClearInterruptRequest = fn(&mut GbaMachine, GbaInterruptKind);
type WriteInterruptEnableMask = fn(&mut GbaMachine, u16);
type WriteMasterInterruptEnable = fn(&mut GbaMachine, u16);

const ACTIVE_IRQ_DELAY_CYCLES: u32 = 3;
const POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 7;

pub(super) const VBLANK_VCOUNTER_INTERRUPT_MASK: u16 = GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask();
pub(super) const VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK: u16 =
    GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask();

pub(super) fn configure_active_vblank_and_vcounter_irqs(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            machine
                .ppu_controller
                .write_display_status(register_bank, 0xA028)?;
            Ok(())
        })
        .unwrap();

    let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(step_outcome.ppu_step_outcome().vcounter_match_count(), 1);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & VBLANK_VCOUNTER_INTERRUPT_MASK,
                VBLANK_VCOUNTER_INTERRUPT_MASK
            );
            Ok(())
        })
        .unwrap();
}

pub(super) fn no_request_preparation(_machine: &mut GbaMachine) {}

pub(super) fn assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine();
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    prepare_request(&mut machine);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);
    if let Some(interrupt_enable_mask) = post_request_interrupt_enable_mask {
        write_interrupt_enable_mask(&mut machine, interrupt_enable_mask);
    }

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
    test_program_address: u32,
) {
    let mut machine = build_game_pak_test_machine();
    write_word(&mut machine, test_program_address, 0xE3A0_1001);
    write_word(&mut machine, test_program_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, test_program_address);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    prepare_request(&mut machine);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);
    if let Some(interrupt_enable_mask) = post_request_interrupt_enable_mask {
        write_interrupt_enable_mask(&mut machine, interrupt_enable_mask);
    }

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            Ok(())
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
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_either_competing_ppu_request_is_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
) {
    let mut machine = build_game_pak_test_machine();
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    prepare_request(&mut machine);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);
    if let Some(interrupt_enable_mask) = post_request_interrupt_enable_mask {
        write_interrupt_enable_mask(&mut machine, interrupt_enable_mask);
    }

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_simultaneous_ppu_irq_service_but_before_either_request_is_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    test_program_address: u32,
) {
    let mut machine = build_game_pak_test_machine();
    write_word(&mut machine, test_program_address, 0xE3A0_1001);
    write_word(&mut machine, test_program_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, test_program_address);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    prepare_request(&mut machine);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);
    if let Some(interrupt_enable_mask) = post_request_interrupt_enable_mask {
        write_interrupt_enable_mask(&mut machine, interrupt_enable_mask);
    }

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

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_either_competing_ppu_request_is_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_fresh_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine();
    prepare_request(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_initial_game_pak_irq(&mut machine);
    if let Some(interrupt_enable_mask) = post_request_interrupt_enable_mask {
        write_interrupt_enable_mask(&mut machine, interrupt_enable_mask);
    }

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();

    request_fresh_game_pak_irq(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    reenabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine();
    prepare_request(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    write_interrupt_enable_mask(&mut machine, reenabled_interrupt_mask);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    reenabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
) {
    let mut machine = build_game_pak_test_machine();
    prepare_request(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    write_interrupt_enable_mask(&mut machine, reenabled_interrupt_mask);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            assert_eq!(register_bank.interrupt_enable(), reenabled_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_fresh_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    reenabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine();
    prepare_request(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_initial_game_pak_irq(&mut machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_INTERRUPT_MASK);
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    request_fresh_game_pak_irq(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), initial_enabled_interrupt_mask);
            Ok(())
        })
        .unwrap();

    write_interrupt_enable_mask(&mut machine, reenabled_interrupt_mask);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), reenabled_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_once_both_competing_ppu_requests_are_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
    initial_enabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine();
    prepare_request(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
    initial_enabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
) {
    let mut machine = build_game_pak_test_machine();
    prepare_request(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(&mut machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    prepare_request: PrepareRequest,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_fresh_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
    initial_enabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine();
    prepare_request(&mut machine);
    configure_active_vblank_and_vcounter_irqs(&mut machine, initial_enabled_interrupt_mask);
    configure_game_pak_irq_delay_if_needed(&mut machine, configure_game_pak_irq_delay, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_initial_game_pak_irq(&mut machine);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);

    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), VBLANK_VCOUNTER_INTERRUPT_MASK);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::VCounter.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    request_fresh_game_pak_irq(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}

pub(super) fn assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        post_request_interrupt_enable_mask,
        game_pak_delay_configuration_value,
        expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
    test_program_address: u32,
) {
    assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        post_request_interrupt_enable_mask,
        game_pak_delay_configuration_value,
        expected_game_pak_irq_delay_cycles,
        test_program_address,
    );
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_either_competing_ppu_request_is_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
) {
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_either_competing_ppu_request_is_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        post_request_interrupt_enable_mask,
        game_pak_delay_configuration_value,
    );
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_simultaneous_ppu_irq_service_but_before_either_request_is_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    test_program_address: u32,
) {
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_simultaneous_ppu_irq_service_but_before_either_request_is_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        post_request_interrupt_enable_mask,
        game_pak_delay_configuration_value,
        test_program_address,
    );
}

pub(super) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_either_competing_ppu_request_is_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_fresh_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    post_request_interrupt_enable_mask: Option<u16>,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_either_competing_ppu_request_is_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_initial_game_pak_irq,
        request_fresh_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        post_request_interrupt_enable_mask,
        game_pak_delay_configuration_value,
        expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    reenabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        reenabled_interrupt_mask,
        game_pak_delay_configuration_value,
        expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    reenabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
) {
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        reenabled_interrupt_mask,
        game_pak_delay_configuration_value,
    );
}

pub(super) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_fresh_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    initial_enabled_interrupt_mask: u16,
    reenabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_initial_game_pak_irq,
        request_fresh_game_pak_irq,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        initial_enabled_interrupt_mask,
        reenabled_interrupt_mask,
        game_pak_delay_configuration_value,
        expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
    initial_enabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_once_both_competing_ppu_requests_are_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_master_interrupt_enable,
        initial_enabled_interrupt_mask,
        game_pak_delay_configuration_value,
        expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
    initial_enabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
) {
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_game_pak_irq,
        clear_interrupt_request,
        write_master_interrupt_enable,
        initial_enabled_interrupt_mask,
        game_pak_delay_configuration_value,
    );
}

pub(super) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_fresh_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
    initial_enabled_interrupt_mask: u16,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared(
        build_game_pak_test_machine,
        no_request_preparation,
        configure_game_pak_irq_delay,
        request_initial_game_pak_irq,
        request_fresh_game_pak_irq,
        clear_interrupt_request,
        write_master_interrupt_enable,
        initial_enabled_interrupt_mask,
        game_pak_delay_configuration_value,
        expected_game_pak_irq_delay_cycles,
    );
}

fn configure_game_pak_irq_delay_if_needed(
    machine: &mut GbaMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    game_pak_delay_configuration_value: Option<u8>,
) {
    if let (Some(configure_game_pak_irq_delay), Some(configuration_value)) = (configure_game_pak_irq_delay, game_pak_delay_configuration_value) {
        configure_game_pak_irq_delay(machine, configuration_value);
    }
}
