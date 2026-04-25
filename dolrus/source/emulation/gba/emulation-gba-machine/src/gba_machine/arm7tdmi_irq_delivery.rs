use common_errors::DolrusError;
use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt, service_pending_interrupt_request};
use emulation_gba_io::GbaIoRegisterBank;

use super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};

const GBA_ARM7TDMI_IRQ_ENTRY_DELAY_CYCLE_COUNT: u32 = 7;
const GBA_GAME_PAK_INTERRUPT_MASK: u16 = GbaInterruptKind::GamePak.bit_mask();
const GBA_STOP_WAKE_INTERRUPT_MASK: u16 = GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::Keypad.bit_mask() | GbaInterruptKind::Serial.bit_mask();

pub(super) fn synchronize_arm7tdmi_irq_entry_delay(machine: &mut GbaMachine) -> Result<(), DolrusError> {
    refresh_cached_interrupt_control_state(machine)?;
    let cached_interrupt_enable = machine.arm7tdmi_cached_interrupt_enable;
    let cached_interrupt_request = machine.arm7tdmi_cached_interrupt_request;
    let cached_master_interrupt_enable = machine.arm7tdmi_cached_master_interrupt_enable;
    let stop_wake_enabled_pending_interrupt_mask = enabled_pending_interrupts_from_raw(cached_interrupt_enable, cached_interrupt_request);
    let irq_entry_delay_remaining_cycles = &mut machine.arm7tdmi_irq_entry_delay_remaining_cycles;
    let active_game_pak_irq_entry_delay_cycles = &mut machine.active_game_pak_irq_entry_delay_cycles;
    let pending_game_pak_irq_entry_delay_cycles = &mut machine.pending_game_pak_irq_entry_delay_cycles;
    let arm7tdmi_low_power_state = machine.arm7tdmi_low_power_state;
    let program_status_register = machine.arm7tdmi_register_file.program_status_register();
    synchronize_arm7tdmi_irq_entry_delay_from_raw_interrupt_state(
        cached_interrupt_enable,
        cached_interrupt_request,
        cached_master_interrupt_enable,
        irq_entry_delay_remaining_cycles,
        active_game_pak_irq_entry_delay_cycles,
        pending_game_pak_irq_entry_delay_cycles,
    );
    if matches!(arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop))
        && stop_wake_enabled_pending_interrupt_mask & GBA_STOP_WAKE_INTERRUPT_MASK == 0
    {
        *irq_entry_delay_remaining_cycles = None;
    }

    if program_status_register.irq_disabled() && program_status_register.try_privilege_mode()? != ArmPrivilegeMode::Irq {
        cancel_arm7tdmi_irq_entry_delay_for_cpu_masked_low_power_wake(machine)?;
    }
    machine.invalidate_runtime_irq_deadline();

    Ok(())
}

pub(super) fn synchronize_arm7tdmi_irq_entry_delay_from_register_bank(
    register_bank: &GbaIoRegisterBank,
    irq_entry_delay_remaining_cycles: &mut Option<u32>,
    active_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
) {
    synchronize_arm7tdmi_irq_entry_delay_from_raw_interrupt_state(
        register_bank.interrupt_enable(),
        register_bank.interrupt_request(),
        register_bank.master_interrupt_enable(),
        irq_entry_delay_remaining_cycles,
        active_game_pak_irq_entry_delay_cycles,
        pending_game_pak_irq_entry_delay_cycles,
    );
}

fn synchronize_arm7tdmi_irq_entry_delay_from_raw_interrupt_state(
    interrupt_enable: u16,
    interrupt_request: u16,
    master_interrupt_enable: u16,
    irq_entry_delay_remaining_cycles: &mut Option<u32>,
    active_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
) {
    let irq_delay_was_inactive = irq_entry_delay_remaining_cycles.is_none();
    let serviceable_pending_interrupt_mask = irq_delay_serviceable_pending_interrupts_from_raw(interrupt_enable, interrupt_request, master_interrupt_enable);
    if interrupt_request & GBA_GAME_PAK_INTERRUPT_MASK == 0 {
        *active_game_pak_irq_entry_delay_cycles = None;
        *pending_game_pak_irq_entry_delay_cycles = None;
    } else if serviceable_pending_interrupt_mask == 0 && pending_game_pak_irq_entry_delay_cycles.is_none() && irq_entry_delay_remaining_cycles.is_some() {
        *pending_game_pak_irq_entry_delay_cycles = active_game_pak_irq_entry_delay_cycles.take();
    }

    let has_serviceable_pending_interrupts = serviceable_pending_interrupt_mask != 0;
    let should_rearm_deferred_game_pak_irq_delay = should_rearm_deferred_game_pak_irq_delay(
        serviceable_pending_interrupt_mask,
        *irq_entry_delay_remaining_cycles,
        *pending_game_pak_irq_entry_delay_cycles,
    );

    *irq_entry_delay_remaining_cycles = match (*irq_entry_delay_remaining_cycles, has_serviceable_pending_interrupts) {
        (Some(remaining_cycle_count), true) => Some(remaining_cycle_count),
        (None, true) => Some(GBA_ARM7TDMI_IRQ_ENTRY_DELAY_CYCLE_COUNT),
        (_, false) => None,
    };

    if should_rearm_deferred_game_pak_irq_delay {
        *irq_entry_delay_remaining_cycles = Some(GBA_ARM7TDMI_IRQ_ENTRY_DELAY_CYCLE_COUNT);
    }

    if !should_apply_deferred_game_pak_irq_delay(
        irq_delay_was_inactive,
        should_rearm_deferred_game_pak_irq_delay,
        serviceable_pending_interrupt_mask,
    ) {
        return;
    }

    let Some(additional_delay_cycle_count) = pending_game_pak_irq_entry_delay_cycles.take() else {
        return;
    };
    if additional_delay_cycle_count == 0 {
        return;
    }

    let Some(remaining_irq_entry_delay_cycle_count) = irq_entry_delay_remaining_cycles.as_mut() else {
        return;
    };
    *remaining_irq_entry_delay_cycle_count = remaining_irq_entry_delay_cycle_count.saturating_add(additional_delay_cycle_count);
    *active_game_pak_irq_entry_delay_cycles = Some(additional_delay_cycle_count);
}

fn should_rearm_deferred_game_pak_irq_delay(
    serviceable_pending_interrupt_mask: u16,
    irq_entry_delay_remaining_cycles: Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: Option<u32>,
) -> bool {
    irq_entry_delay_remaining_cycles.is_some()
        && pending_game_pak_irq_entry_delay_cycles.is_some()
        && serviceable_pending_interrupt_mask == GBA_GAME_PAK_INTERRUPT_MASK
}

fn should_apply_deferred_game_pak_irq_delay(
    irq_delay_was_inactive: bool,
    should_rearm_deferred_game_pak_irq_delay: bool,
    serviceable_pending_interrupt_mask: u16,
) -> bool {
    serviceable_pending_interrupt_mask == GBA_GAME_PAK_INTERRUPT_MASK && (irq_delay_was_inactive || should_rearm_deferred_game_pak_irq_delay)
}

fn irq_delay_serviceable_pending_interrupts(register_bank: &GbaIoRegisterBank) -> u16 {
    irq_delay_serviceable_pending_interrupts_from_raw(
        register_bank.interrupt_enable(),
        register_bank.interrupt_request(),
        register_bank.master_interrupt_enable(),
    )
}

const fn irq_delay_serviceable_pending_interrupts_from_raw(
    interrupt_enable: u16,
    interrupt_request: u16,
    master_interrupt_enable: u16,
) -> u16 {
    if master_interrupt_enable == 0 {
        return 0;
    }

    enabled_pending_interrupts_from_raw(interrupt_enable, interrupt_request)
}

const fn enabled_pending_interrupts_from_raw(
    interrupt_enable: u16,
    interrupt_request: u16,
) -> u16 {
    interrupt_enable & interrupt_request
}

fn refresh_cached_interrupt_control_state(machine: &mut GbaMachine) -> Result<(), DolrusError> {
    let register_bank = machine.memory_map.io_register_bank()?;
    let interrupt_control_state_generation = register_bank.interrupt_control_state_generation();
    if interrupt_control_state_generation == machine.arm7tdmi_cached_interrupt_control_generation {
        return Ok(());
    }
    let interrupt_enable = register_bank.interrupt_enable();
    let interrupt_request = register_bank.interrupt_request();
    let master_interrupt_enable = register_bank.master_interrupt_enable();

    machine.arm7tdmi_cached_interrupt_control_generation = interrupt_control_state_generation;
    machine.arm7tdmi_cached_interrupt_enable = interrupt_enable;
    machine.arm7tdmi_cached_interrupt_request = interrupt_request;
    machine.arm7tdmi_cached_master_interrupt_enable = master_interrupt_enable;
    Ok(())
}

const fn cached_enabled_pending_interrupts(machine: &GbaMachine) -> u16 {
    enabled_pending_interrupts_from_raw(machine.arm7tdmi_cached_interrupt_enable, machine.arm7tdmi_cached_interrupt_request)
}

pub(super) fn latch_pending_game_pak_irq_entry_delay_if_not_immediately_serviceable(
    register_bank: &GbaIoRegisterBank,
    pending_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    additional_delay_cycle_count: u32,
) {
    if additional_delay_cycle_count == 0 || pending_game_pak_irq_entry_delay_cycles.is_some() {
        return;
    }
    if register_bank.interrupt_request() & GBA_GAME_PAK_INTERRUPT_MASK == 0 {
        return;
    }
    let serviceable_pending_interrupt_mask = irq_delay_serviceable_pending_interrupts(register_bank);
    let game_pak_is_the_only_serviceable_interrupt = serviceable_pending_interrupt_mask == GBA_GAME_PAK_INTERRUPT_MASK;
    if game_pak_is_the_only_serviceable_interrupt {
        return;
    }

    *pending_game_pak_irq_entry_delay_cycles = Some(additional_delay_cycle_count);
}

pub(super) fn request_game_pak_interrupt_from_register_bank(
    register_bank: &mut GbaIoRegisterBank,
    irq_entry_delay_remaining_cycles: &mut Option<u32>,
    active_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    additional_irq_entry_delay_cycles: u32,
) {
    let irq_delay_was_inactive = irq_entry_delay_remaining_cycles.is_none();
    request_interrupt(register_bank, GbaInterruptKind::GamePak);
    synchronize_arm7tdmi_irq_entry_delay_from_register_bank(
        register_bank,
        irq_entry_delay_remaining_cycles,
        active_game_pak_irq_entry_delay_cycles,
        pending_game_pak_irq_entry_delay_cycles,
    );
    latch_pending_game_pak_irq_entry_delay_if_not_immediately_serviceable(
        register_bank,
        pending_game_pak_irq_entry_delay_cycles,
        additional_irq_entry_delay_cycles,
    );

    if !irq_delay_was_inactive || additional_irq_entry_delay_cycles == 0 {
        return;
    }

    let Some(remaining_irq_entry_delay_cycle_count) = irq_entry_delay_remaining_cycles.as_mut() else {
        return;
    };
    *remaining_irq_entry_delay_cycle_count = remaining_irq_entry_delay_cycle_count.saturating_add(additional_irq_entry_delay_cycles);
    *active_game_pak_irq_entry_delay_cycles = Some(additional_irq_entry_delay_cycles);
}

pub(super) fn consume_arm7tdmi_irq_entry_delay_cycles(
    machine: &mut GbaMachine,
    additional_active_cycle_count: u32,
) {
    let Some(remaining_irq_entry_delay_cycle_count) = machine.arm7tdmi_irq_entry_delay_remaining_cycles else {
        return;
    };

    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(remaining_irq_entry_delay_cycle_count.saturating_sub(additional_active_cycle_count));
    machine.invalidate_runtime_irq_deadline();
}

pub(super) fn arm7tdmi_low_power_state_wake_condition_is_met(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    let Some(low_power_state) = machine.arm7tdmi_low_power_state else {
        return Ok(true);
    };
    refresh_cached_interrupt_control_state(machine)?;

    Ok(match low_power_state {
        GbaMachineArm7tdmiLowPowerState::Halt => cached_enabled_pending_interrupts(machine) != 0,
        GbaMachineArm7tdmiLowPowerState::Stop => cached_enabled_pending_interrupts(machine) & GBA_STOP_WAKE_INTERRUPT_MASK != 0,
    })
}

pub(super) fn cancel_arm7tdmi_irq_entry_delay_for_cpu_masked_low_power_wake(machine: &mut GbaMachine) -> Result<(), DolrusError> {
    refresh_cached_interrupt_control_state(machine)?;
    let game_pak_request_is_pending = machine.arm7tdmi_cached_interrupt_request & GBA_GAME_PAK_INTERRUPT_MASK != 0;

    if game_pak_request_is_pending && machine.pending_game_pak_irq_entry_delay_cycles.is_none() {
        machine.pending_game_pak_irq_entry_delay_cycles = machine.active_game_pak_irq_entry_delay_cycles.take();
    }

    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;
    machine.invalidate_runtime_irq_deadline();
    Ok(())
}

pub(super) fn service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    if !matches!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(0)) {
        return Ok(false);
    }

    service_pending_arm7tdmi_interrupt_request(machine)
}

pub(super) fn service_pending_arm7tdmi_interrupt_request(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    let bios_loaded = machine.memory_map.bios_loaded()?;
    if !bios_loaded && machine.no_bios_irq_handler_active {
        return Ok(false);
    }

    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;
    refresh_cached_interrupt_control_state(machine)?;
    let enabled_pending_interrupt_mask = cached_enabled_pending_interrupts(machine);
    if enabled_pending_interrupt_mask == 0 {
        return Ok(false);
    }

    let interrupt_was_serviced = {
        let register_file = &mut machine.arm7tdmi_register_file;
        let memory_map = &machine.memory_map;
        memory_map.with_io_register_bank(|register_bank| service_pending_interrupt_request(register_bank, register_file))?
    };

    if interrupt_was_serviced {
        if !bios_loaded {
            machine.record_no_bios_irq_acknowledge_flags(enabled_pending_interrupt_mask)?;
            machine.no_bios_irq_handler_active = true;
        }
        machine.arm7tdmi_game_pak_prefetch_state = None;
        machine.arm7tdmi_next_instruction_fetch_is_sequential = false;
    }

    Ok(interrupt_was_serviced)
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_gba_interrupts::GbaInterruptKind;
    use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

    use super::{GBA_ARM7TDMI_IRQ_ENTRY_DELAY_CYCLE_COUNT, synchronize_arm7tdmi_irq_entry_delay};
    use crate::gba_machine::GbaMachine;

    #[test]
    fn synchronize_irq_entry_delay_refreshes_cached_interrupt_state_after_direct_io_writes() -> Result<(), DolrusError> {
        let mut machine = GbaMachine::new()?;
        let interrupt_mask = GbaInterruptKind::VBlank.bit_mask();

        machine.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), interrupt_mask)?;
            register_bank.request_interrupts(interrupt_mask);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })?;

        synchronize_arm7tdmi_irq_entry_delay(&mut machine)?;

        assert_eq!(machine.arm7tdmi_cached_interrupt_enable, interrupt_mask);
        assert_eq!(machine.arm7tdmi_cached_interrupt_request, interrupt_mask);
        assert_eq!(machine.arm7tdmi_cached_master_interrupt_enable, 1);
        assert_eq!(
            machine.arm7tdmi_irq_entry_delay_remaining_cycles,
            Some(GBA_ARM7TDMI_IRQ_ENTRY_DELAY_CYCLE_COUNT)
        );
        Ok(())
    }
}
