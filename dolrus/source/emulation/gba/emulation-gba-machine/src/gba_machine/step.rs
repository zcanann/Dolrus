use common_errors::DolrusError;
use emulation_gba_audio::GbaAudioTimerStepOutcome;
use emulation_gba_dma::GbaDmaTransferTiming;
use emulation_gba_interrupts::{GbaInterruptKind, enabled_pending_interrupts, has_enabled_pending_interrupts, service_pending_interrupt_request};
use emulation_gba_ppu::GbaPpuStepOutcome;

use super::audio_dma_request::request_audio_dma_refills as request_special_audio_dma_refills;
use super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use crate::GbaMachineStepOutcome;

const GBA_ARM7TDMI_IRQ_ENTRY_DELAY_CYCLE_COUNT: u32 = 7;
const GBA_STOP_WAKE_INTERRUPT_MASK: u16 = GbaInterruptKind::GamePak.bit_mask() | GbaInterruptKind::Keypad.bit_mask() | GbaInterruptKind::Serial.bit_mask();

impl GbaMachine {
    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMachineStepOutcome, DolrusError> {
        let arm7tdmi_step_outcome = execute_arm7tdmi_instruction_budget(self, elapsed_cycles)?;
        let machine_active_cycle_count = arm7tdmi_step_outcome.machine_active_cycle_count;
        let (timer_step_outcome, audio_step_outcome, ppu_step_outcome, serial_step_outcome) = if machine_active_cycle_count == 0 {
            (Default::default(), Default::default(), Default::default(), Default::default())
        } else {
            let timer_step_outcome = {
                let timer_controller = &mut self.timer_controller;
                let memory_map = &mut self.memory_map;
                memory_map.with_io_register_bank_mut(|register_bank| timer_controller.step(register_bank, machine_active_cycle_count))?
            };

            let audio_step_outcome = {
                let audio_controller = &mut self.audio_controller;
                let memory_map = &self.memory_map;
                memory_map.with_io_register_bank(|register_bank| audio_controller.sample_timer_overflows(register_bank, &timer_step_outcome))?
            };

            let ppu_step_outcome = step_ppu_and_capture_visible_frame(self, machine_active_cycle_count)?;

            let serial_step_outcome = {
                let serial_controller = &mut self.serial_controller;
                let memory_map = &self.memory_map;
                memory_map.with_io_register_bank(|register_bank| serial_controller.step_local_transfer_cycles(register_bank, machine_active_cycle_count))?
            };

            (timer_step_outcome, audio_step_outcome, ppu_step_outcome, serial_step_outcome)
        };

        let (audio_dma_activation_count, audio_dma_transfer_count) = if machine_active_cycle_count == 0 {
            (0, 0)
        } else {
            request_audio_dma_refills(self, &audio_step_outcome)?
        };
        let (hblank_dma_activation_count, hblank_dma_transfer_count) = if machine_active_cycle_count == 0 {
            (0, 0)
        } else {
            request_dma_timing(self, GbaDmaTransferTiming::HBlank, ppu_step_outcome.hblank_start_count())?
        };
        let (vblank_dma_activation_count, vblank_dma_transfer_count) = if machine_active_cycle_count == 0 {
            (0, 0)
        } else {
            request_dma_timing(self, GbaDmaTransferTiming::VBlank, ppu_step_outcome.vblank_entry_count())?
        };
        let serviced_dma_transfer_count = arm7tdmi_step_outcome
            .serviced_dma_transfer_count
            .checked_add(audio_dma_transfer_count)
            .and_then(|count| count.checked_add(hblank_dma_transfer_count))
            .and_then(|count| count.checked_add(vblank_dma_transfer_count))
            .ok_or_else(|| DolrusError::new("gba machine step serviced DMA transfer count overflowed"))?;
        let completed_frame_handoff_count = ppu_step_outcome.vblank_entry_count();
        let latest_completed_frame_index = if completed_frame_handoff_count == 0 {
            None
        } else {
            Some(
                self.completed_frame()
                    .ok_or_else(|| DolrusError::new("gba machine step recorded completed frame handoffs without publishing a completed frame snapshot"))?
                    .frame_index(),
            )
        };

        let mut step_outcome = GbaMachineStepOutcome::new(ppu_step_outcome, timer_step_outcome, audio_step_outcome, serial_step_outcome);
        step_outcome.record_executed_arm7tdmi_instructions(arm7tdmi_step_outcome.executed_instruction_count);
        if let Some(latest_completed_frame_index) = latest_completed_frame_index {
            step_outcome.record_completed_frame_handoffs(completed_frame_handoff_count, latest_completed_frame_index);
        }
        for _activation_index in 0..audio_dma_activation_count {
            step_outcome.record_special_dma_activation();
        }
        for _activation_index in 0..hblank_dma_activation_count {
            step_outcome.record_hblank_dma_activation();
        }
        for _activation_index in 0..vblank_dma_activation_count {
            step_outcome.record_vblank_dma_activation();
        }
        step_outcome.record_serviced_dma_transfers(serviced_dma_transfer_count);

        Ok(step_outcome)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiStepOutcome {
    executed_instruction_count: u32,
    machine_active_cycle_count: u32,
    serviced_dma_transfer_count: u32,
}

fn execute_arm7tdmi_instruction_budget(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
) -> Result<GbaMachineArm7tdmiStepOutcome, DolrusError> {
    let mut step_outcome = GbaMachineArm7tdmiStepOutcome::default();
    if elapsed_cycles == 0 {
        return Ok(step_outcome);
    }

    schedule_arm7tdmi_irq_entry_delay_if_needed(machine)?;

    let overrun_cycle_count = elapsed_cycles.min(machine.arm7tdmi_cycle_overrun);
    machine.arm7tdmi_cycle_overrun -= overrun_cycle_count;
    consume_machine_active_cycles(machine, &mut step_outcome, overrun_cycle_count)?;
    service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)?;
    if overrun_cycle_count == elapsed_cycles {
        return Ok(step_outcome);
    }
    let mut available_cycles = elapsed_cycles - overrun_cycle_count;

    if matches!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop)) && !arm7tdmi_low_power_state_wake_condition_is_met(machine)? {
        return Ok(step_outcome);
    }

    step_outcome.serviced_dma_transfer_count = step_outcome
        .serviced_dma_transfer_count
        .checked_add(machine.service_all_pending_dma_transfers()?)
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed before instruction execution"))?;
    if !machine.arm7tdmi_execution_enabled {
        record_low_power_or_idle_machine_cycles(&mut step_outcome, machine, available_cycles)?;
        return Ok(step_outcome);
    }

    while available_cycles != 0 {
        let had_low_power_state = machine.arm7tdmi_low_power_state.is_some();
        let wake_condition_was_met = resume_arm7tdmi_from_low_power_state_if_wake_condition_is_met(machine)?;
        if had_low_power_state && !wake_condition_was_met {
            record_low_power_or_idle_machine_cycles(&mut step_outcome, machine, available_cycles)?;
            break;
        }
        let resumed_from_low_power_state = had_low_power_state && wake_condition_was_met;

        if resumed_from_low_power_state {
            service_pending_arm7tdmi_interrupt_request(machine)?;
        } else {
            schedule_arm7tdmi_irq_entry_delay_if_needed(machine)?;
            consume_cycles_until_irq_entry_deadline_if_due(machine, &mut step_outcome, &mut available_cycles)?;
            if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
                continue;
            }
            if available_cycles == 0 {
                break;
            }
        }

        let instruction_step = machine.execute_next_arm7tdmi_instruction()?;
        if instruction_step.cycle_count() == 0 {
            return Err(DolrusError::new("gba machine ARM7TDMI timing recorded a zero-cycle instruction"));
        }
        step_outcome.executed_instruction_count = step_outcome
            .executed_instruction_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during machine stepping"))?;
        step_outcome.serviced_dma_transfer_count = step_outcome
            .serviced_dma_transfer_count
            .checked_add(machine.service_all_pending_dma_transfers()?)
            .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed after instruction execution"))?;
        consume_machine_active_cycles(machine, &mut step_outcome, instruction_step.cycle_count().min(available_cycles))?;

        if instruction_step.cycle_count() > available_cycles {
            machine.arm7tdmi_cycle_overrun = instruction_step.cycle_count() - available_cycles;
            available_cycles = 0;
        } else {
            available_cycles -= instruction_step.cycle_count();
        }
    }

    Ok(step_outcome)
}

fn record_machine_active_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepOutcome,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    step_outcome.machine_active_cycle_count = step_outcome
        .machine_active_cycle_count
        .checked_add(additional_active_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI active cycle count overflowed during machine stepping"))?;

    Ok(())
}

fn consume_machine_active_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineArm7tdmiStepOutcome,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    record_machine_active_cycles(step_outcome, additional_active_cycle_count)?;

    let Some(remaining_irq_entry_delay_cycle_count) = machine.arm7tdmi_irq_entry_delay_remaining_cycles else {
        return Ok(());
    };
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(remaining_irq_entry_delay_cycle_count.saturating_sub(additional_active_cycle_count));

    Ok(())
}

fn record_low_power_or_idle_machine_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepOutcome,
    machine: &GbaMachine,
    remaining_available_cycles: u32,
) -> Result<(), DolrusError> {
    let active_cycle_count = match machine.arm7tdmi_low_power_state {
        Some(GbaMachineArm7tdmiLowPowerState::Stop) => 0,
        Some(GbaMachineArm7tdmiLowPowerState::Halt) | None => remaining_available_cycles,
    };

    record_machine_active_cycles(step_outcome, active_cycle_count)
}

fn schedule_arm7tdmi_irq_entry_delay_if_needed(machine: &mut GbaMachine) -> Result<(), DolrusError> {
    if machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_some() {
        return Ok(());
    }

    let should_schedule_irq_entry_delay = {
        let memory_map = &machine.memory_map;
        memory_map.with_io_register_bank(|register_bank| Ok(has_enabled_pending_interrupts(register_bank)))?
    };
    if should_schedule_irq_entry_delay {
        machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(GBA_ARM7TDMI_IRQ_ENTRY_DELAY_CYCLE_COUNT);
    }

    Ok(())
}

fn consume_cycles_until_irq_entry_deadline_if_due(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineArm7tdmiStepOutcome,
    available_cycles: &mut u32,
) -> Result<(), DolrusError> {
    let Some(remaining_irq_entry_delay_cycle_count) = machine.arm7tdmi_irq_entry_delay_remaining_cycles else {
        return Ok(());
    };
    if remaining_irq_entry_delay_cycle_count == 0 || remaining_irq_entry_delay_cycle_count > *available_cycles {
        return Ok(());
    }

    consume_machine_active_cycles(machine, step_outcome, remaining_irq_entry_delay_cycle_count)?;
    *available_cycles -= remaining_irq_entry_delay_cycle_count;
    Ok(())
}

fn resume_arm7tdmi_from_low_power_state_if_wake_condition_is_met(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    let Some(_) = machine.arm7tdmi_low_power_state else {
        return Ok(true);
    };

    let should_resume = arm7tdmi_low_power_state_wake_condition_is_met(machine)?;
    if should_resume {
        machine.arm7tdmi_low_power_state = None;
    }

    Ok(should_resume)
}

fn arm7tdmi_low_power_state_wake_condition_is_met(machine: &GbaMachine) -> Result<bool, DolrusError> {
    let Some(low_power_state) = machine.arm7tdmi_low_power_state else {
        return Ok(true);
    };

    let memory_map = &machine.memory_map;
    Ok(memory_map.with_io_register_bank(|register_bank| {
        Ok(match low_power_state {
            GbaMachineArm7tdmiLowPowerState::Halt => has_enabled_pending_interrupts(register_bank),
            GbaMachineArm7tdmiLowPowerState::Stop => enabled_pending_interrupts(register_bank) & GBA_STOP_WAKE_INTERRUPT_MASK != 0,
        })
    })?)
}

fn service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    if !matches!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(0)) {
        return Ok(false);
    }

    service_pending_arm7tdmi_interrupt_request(machine)
}

fn service_pending_arm7tdmi_interrupt_request(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;
    let interrupt_was_serviced = {
        let register_file = &mut machine.arm7tdmi_register_file;
        let memory_map = &machine.memory_map;
        memory_map.with_io_register_bank(|register_bank| service_pending_interrupt_request(register_bank, register_file))?
    };

    if interrupt_was_serviced {
        machine.arm7tdmi_game_pak_prefetch_state = None;
        machine.arm7tdmi_next_instruction_fetch_is_sequential = false;
    }

    Ok(interrupt_was_serviced)
}

fn request_audio_dma_refills(
    machine: &mut GbaMachine,
    audio_step_outcome: &GbaAudioTimerStepOutcome,
) -> Result<(u32, u32), DolrusError> {
    let audio_dma_bindings = machine.audio_dma_bindings;
    let audio_dma_activation_count = {
        let dma_controller = &mut machine.dma_controller;
        let memory_map = &machine.memory_map;
        request_special_audio_dma_refills(dma_controller, memory_map, audio_dma_bindings, audio_step_outcome)?
    };

    let serviced_dma_transfer_count = if audio_dma_activation_count == 0 {
        0
    } else {
        machine.service_all_pending_dma_transfers()?
    };

    Ok((audio_dma_activation_count, serviced_dma_transfer_count))
}

fn request_dma_timing(
    machine: &mut GbaMachine,
    timing: GbaDmaTransferTiming,
    trigger_count: u32,
) -> Result<(u32, u32), DolrusError> {
    if trigger_count == 0 {
        return Ok((0, 0));
    }

    let mut activation_count = 0;
    let mut serviced_dma_transfer_count = 0;

    for _trigger_index in 0..trigger_count {
        let activated_any_channel = {
            let dma_controller = &mut machine.dma_controller;
            let memory_map = &machine.memory_map;
            memory_map.with_io_register_bank(|register_bank| dma_controller.request_timing(register_bank, timing))?
        };

        if !activated_any_channel {
            continue;
        }

        activation_count += 1;
        serviced_dma_transfer_count += machine.service_all_pending_dma_transfers()?;
    }

    Ok((activation_count, serviced_dma_transfer_count))
}

fn step_ppu_and_capture_visible_frame(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
) -> Result<GbaPpuStepOutcome, DolrusError> {
    let mut remaining_cycles = elapsed_cycles;
    let mut total_step_outcome = GbaPpuStepOutcome::default();

    while remaining_cycles != 0 {
        let cycles_until_next_phase_edge = machine.ppu_controller.cycles_until_next_phase_edge();
        if cycles_until_next_phase_edge == 0 {
            return Err(DolrusError::new(
                "gba machine cannot advance the PPU because the next phase edge is zero cycles away",
            ));
        }

        let ppu_step_cycles = remaining_cycles.min(cycles_until_next_phase_edge);
        let ppu_step_outcome = {
            let ppu_controller = &mut machine.ppu_controller;
            let memory_map = &mut machine.memory_map;
            memory_map.with_io_register_bank_mut(|register_bank| ppu_controller.step(register_bank, ppu_step_cycles))?
        };

        if ppu_step_outcome.hblank_start_count() != 0 {
            machine.capture_current_visible_scanline()?;
        }
        if ppu_step_outcome.vblank_entry_count() != 0 {
            machine.latch_completed_visible_frame()?;
        }
        if ppu_step_outcome.frame_start_count() != 0 {
            machine.clear_visible_frame();
        }

        total_step_outcome.accumulate(ppu_step_outcome);
        remaining_cycles -= ppu_step_cycles;
    }

    Ok(total_step_outcome)
}
