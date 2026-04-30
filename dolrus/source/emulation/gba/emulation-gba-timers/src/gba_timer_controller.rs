mod register_write_dispatch;

use common_errors::DolrusError;
use common_types::{ScratchSpan, ScratchVec};
use emulation_gba_interrupts::request_interrupt;
use emulation_gba_io::GbaIoRegisterBank;

use crate::gba_timer_step_outcome::record_timer_overflow_in_scratch;
use crate::{GBA_TIMER_COUNT, GbaTimerControl, GbaTimerId, GbaTimerStepChunk, GbaTimerStepOutcome};

const GBA_TIMER_OVERFLOW_MODULUS: u32 = 0x1_0000;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaTimerController {
    active_direct_timer_mask: u8,
    channels: [GbaTimerChannelState; GBA_TIMER_COUNT],
    step_overflow_post_event_cycle_count_scratch: ScratchVec<u32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaTimerChannelState {
    control: GbaTimerControl,
    counter_value: u16,
    prescaler_cycle_remainder: u32,
    reload_value: u16,
}

impl Default for GbaTimerChannelState {
    fn default() -> Self {
        Self {
            control: GbaTimerControl::new(0),
            counter_value: 0,
            prescaler_cycle_remainder: 0,
            reload_value: 0,
        }
    }
}

impl GbaTimerController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reload_value(
        &self,
        timer_id: GbaTimerId,
    ) -> u16 {
        self.channels[timer_id.index()].reload_value
    }

    pub fn write_reload(
        &mut self,
        timer_id: GbaTimerId,
        reload_value: u16,
    ) {
        self.channels[timer_id.index()].reload_value = reload_value;
    }

    pub fn write_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        timer_id: GbaTimerId,
        control_value: u16,
    ) -> Result<(), DolrusError> {
        let next_control = GbaTimerControl::new(control_value);
        register_bank.write_halfword(u32::from(timer_id.control_register_offset()), next_control.raw_value())?;

        let channel_state = &mut self.channels[timer_id.index()];
        let previous_control = channel_state.control;
        let should_reset_phase = previous_control.enabled() != next_control.enabled()
            || previous_control.prescaler_divider() != next_control.prescaler_divider()
            || previous_control.effective_count_up(timer_id) != next_control.effective_count_up(timer_id);

        if should_reset_phase {
            channel_state.prescaler_cycle_remainder = 0;
        }

        channel_state.control = next_control;
        let reload_value = channel_state.reload_value;
        self.set_active_direct_timer(timer_id, next_control.enabled() && !next_control.effective_count_up(timer_id));

        if !previous_control.enabled() && next_control.enabled() {
            self.write_counter(register_bank, timer_id, reload_value)?;
        }

        Ok(())
    }

    #[deprecated(note = "Prefer step_into_scratch(...) so the caller owns reusable overflow scratch instead of allocating an owned step outcome.")]
    #[doc(hidden)]
    pub fn step(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        elapsed_cycles: u32,
    ) -> Result<GbaTimerStepOutcome, DolrusError> {
        let mut overflow_post_event_cycle_count_scratch = std::mem::take(&mut self.step_overflow_post_event_cycle_count_scratch);
        overflow_post_event_cycle_count_scratch.reset();
        let step_chunk = self.step_into_scratch(register_bank, elapsed_cycles, &mut overflow_post_event_cycle_count_scratch)?;
        let step_outcome = GbaTimerStepOutcome::from_chunk(step_chunk, overflow_post_event_cycle_count_scratch.as_slice());
        self.step_overflow_post_event_cycle_count_scratch = overflow_post_event_cycle_count_scratch;
        Ok(step_outcome)
    }

    pub fn step_into_scratch(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        elapsed_cycles: u32,
        overflow_post_event_cycle_count_scratch: &mut ScratchVec<u32>,
    ) -> Result<GbaTimerStepChunk, DolrusError> {
        let mut overflow_counts = [0u32; GBA_TIMER_COUNT];
        let mut overflow_post_event_cycle_count_spans = [ScratchSpan::empty(); GBA_TIMER_COUNT];

        if elapsed_cycles == 0 {
            return Ok(GbaTimerStepChunk::new(overflow_counts, overflow_post_event_cycle_count_spans));
        }

        for timer_id in GbaTimerId::ALL {
            self.step_direct_timer(
                register_bank,
                timer_id,
                elapsed_cycles,
                &mut overflow_counts,
                overflow_post_event_cycle_count_scratch,
                &mut overflow_post_event_cycle_count_spans,
            )?;
        }

        Ok(GbaTimerStepChunk::new(overflow_counts, overflow_post_event_cycle_count_spans))
    }

    pub fn can_step_eventlessly(
        &self,
        elapsed_cycles: u32,
    ) -> bool {
        self.cycles_until_next_eventless_boundary()
            .is_none_or(|cycles_until_boundary| elapsed_cycles < cycles_until_boundary)
    }

    pub fn cycles_until_next_eventless_boundary(&self) -> Option<u32> {
        if self.active_direct_timer_mask == 0 {
            return None;
        }

        let mut next_boundary_cycle_count: Option<u32> = None;

        for timer_index in 0..GBA_TIMER_COUNT {
            if self.active_direct_timer_mask & timer_mask_for_index(timer_index) == 0 {
                continue;
            }

            let timer_id = GbaTimerId::ALL[timer_index];
            let cycles_until_overflow = self.cycles_until_next_active_direct_overflow(timer_id);

            next_boundary_cycle_count = Some(match next_boundary_cycle_count {
                Some(current_boundary_cycle_count) => current_boundary_cycle_count.min(cycles_until_overflow),
                None => cycles_until_overflow,
            });
        }

        next_boundary_cycle_count
    }

    pub fn step_eventlessly(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        elapsed_cycles: u32,
    ) -> Result<(), DolrusError> {
        if elapsed_cycles == 0 {
            return Ok(());
        }

        if self.active_direct_timer_mask == 0 {
            return Ok(());
        }

        let mut advanced_timer_mask = 0u8;
        for timer_index in 0..GBA_TIMER_COUNT {
            if self.active_direct_timer_mask & timer_mask_for_index(timer_index) == 0 {
                continue;
            }

            let timer_control = self.channels[timer_index].control;
            let prescaler_divider = timer_control.prescaler_divider();
            let channel_state = &mut self.channels[timer_index];
            channel_state.prescaler_cycle_remainder += elapsed_cycles;

            let elapsed_timer_ticks = channel_state.prescaler_cycle_remainder / prescaler_divider;
            channel_state.prescaler_cycle_remainder %= prescaler_divider;
            if elapsed_timer_ticks == 0 {
                continue;
            }

            let next_counter_value = channel_state
                .counter_value
                .checked_add(elapsed_timer_ticks as u16)
                .ok_or_else(|| DolrusError::new("GBA timer eventless stepping overflowed past the timer counter range"))?;
            channel_state.counter_value = next_counter_value;
            advanced_timer_mask |= 1 << timer_index;
        }

        self.sync_visible_counter_readbacks(register_bank, advanced_timer_mask)?;

        Ok(())
    }

    pub fn sync_visible_counter_readbacks(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        timer_mask: u8,
    ) -> Result<(), DolrusError> {
        if timer_mask == 0 {
            return Ok(());
        }

        for timer_index in 0..GBA_TIMER_COUNT {
            if timer_mask & (1 << timer_index) == 0 {
                continue;
            }

            let timer_id = GbaTimerId::ALL[timer_index];
            register_bank.write_visible_readback_halfword(timer_id.counter_register_offset(), self.channels[timer_index].counter_value);
        }

        Ok(())
    }

    fn step_direct_timer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        timer_id: GbaTimerId,
        elapsed_cycles: u32,
        overflow_counts: &mut [u32; GBA_TIMER_COUNT],
        overflow_post_event_cycle_count_scratch: &mut ScratchVec<u32>,
        overflow_post_event_cycle_count_spans: &mut [ScratchSpan; GBA_TIMER_COUNT],
    ) -> Result<(), DolrusError> {
        let timer_control = self.read_control(timer_id);
        if !timer_control.enabled() || timer_control.effective_count_up(timer_id) {
            return Ok(());
        }

        let prescaler_divider = timer_control.prescaler_divider();
        let channel_state = &mut self.channels[timer_id.index()];
        let prescaler_cycle_remainder_before_step = channel_state.prescaler_cycle_remainder;
        channel_state.prescaler_cycle_remainder += elapsed_cycles;

        let elapsed_timer_ticks = channel_state.prescaler_cycle_remainder / prescaler_divider;
        channel_state.prescaler_cycle_remainder %= prescaler_divider;

        if elapsed_timer_ticks == 0 {
            return Ok(());
        }

        self.advance_timer_by_ticks(
            register_bank,
            timer_id,
            elapsed_timer_ticks,
            overflow_counts,
            overflow_post_event_cycle_count_scratch,
            overflow_post_event_cycle_count_spans,
            prescaler_divider,
            prescaler_cycle_remainder_before_step,
            elapsed_cycles,
        )
    }

    fn advance_timer_by_ticks(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        timer_id: GbaTimerId,
        mut elapsed_timer_ticks: u32,
        overflow_counts: &mut [u32; GBA_TIMER_COUNT],
        overflow_post_event_cycle_count_scratch: &mut ScratchVec<u32>,
        overflow_post_event_cycle_count_spans: &mut [ScratchSpan; GBA_TIMER_COUNT],
        prescaler_divider: u32,
        prescaler_cycle_remainder_before_step: u32,
        elapsed_cycles: u32,
    ) -> Result<(), DolrusError> {
        let mut current_counter_value = self.read_counter(timer_id);
        let mut advanced_timer_tick_count = 0u32;

        while elapsed_timer_ticks > 0 {
            let timer_ticks_until_overflow = GBA_TIMER_OVERFLOW_MODULUS - u32::from(current_counter_value);

            if elapsed_timer_ticks < timer_ticks_until_overflow {
                current_counter_value = current_counter_value.wrapping_add(elapsed_timer_ticks as u16);
                self.write_counter(register_bank, timer_id, current_counter_value)?;
                return Ok(());
            }

            advanced_timer_tick_count += timer_ticks_until_overflow;
            let remaining_cycles_after_overflow = remaining_cycles_after_timer_tick_count(
                elapsed_cycles,
                prescaler_divider,
                prescaler_cycle_remainder_before_step,
                advanced_timer_tick_count,
            );
            elapsed_timer_ticks -= timer_ticks_until_overflow;
            self.handle_overflow(
                register_bank,
                timer_id,
                overflow_counts,
                overflow_post_event_cycle_count_scratch,
                overflow_post_event_cycle_count_spans,
                remaining_cycles_after_overflow,
            )?;
            current_counter_value = self.channels[timer_id.index()].reload_value;
        }

        Ok(())
    }

    fn handle_overflow(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        timer_id: GbaTimerId,
        overflow_counts: &mut [u32; GBA_TIMER_COUNT],
        overflow_post_event_cycle_count_scratch: &mut ScratchVec<u32>,
        overflow_post_event_cycle_count_spans: &mut [ScratchSpan; GBA_TIMER_COUNT],
        remaining_cycles_after_overflow: u32,
    ) -> Result<(), DolrusError> {
        let timer_control = self.read_control(timer_id);
        let reload_value = self.channels[timer_id.index()].reload_value;

        self.write_counter(register_bank, timer_id, reload_value)?;
        record_timer_overflow_in_scratch(
            overflow_counts,
            overflow_post_event_cycle_count_scratch,
            overflow_post_event_cycle_count_spans,
            timer_id,
            remaining_cycles_after_overflow,
        );

        if timer_control.irq_enabled() {
            request_interrupt(register_bank, timer_id.interrupt_kind());
        }

        if let Some(next_timer_id) = timer_id.next_timer() {
            self.increment_count_up_timer(
                register_bank,
                next_timer_id,
                overflow_counts,
                overflow_post_event_cycle_count_scratch,
                overflow_post_event_cycle_count_spans,
                remaining_cycles_after_overflow,
            )?;
        }

        Ok(())
    }

    fn increment_count_up_timer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        timer_id: GbaTimerId,
        overflow_counts: &mut [u32; GBA_TIMER_COUNT],
        overflow_post_event_cycle_count_scratch: &mut ScratchVec<u32>,
        overflow_post_event_cycle_count_spans: &mut [ScratchSpan; GBA_TIMER_COUNT],
        remaining_cycles_after_overflow: u32,
    ) -> Result<(), DolrusError> {
        let timer_control = self.read_control(timer_id);
        if !timer_control.enabled() || !timer_control.effective_count_up(timer_id) {
            return Ok(());
        }

        let current_counter_value = self.read_counter(timer_id);
        let incremented_counter_value = current_counter_value.wrapping_add(1);
        self.write_counter(register_bank, timer_id, incremented_counter_value)?;

        if incremented_counter_value == 0 {
            self.handle_overflow(
                register_bank,
                timer_id,
                overflow_counts,
                overflow_post_event_cycle_count_scratch,
                overflow_post_event_cycle_count_spans,
                remaining_cycles_after_overflow,
            )?;
        }

        Ok(())
    }

    fn read_control(
        &self,
        timer_id: GbaTimerId,
    ) -> GbaTimerControl {
        self.channels[timer_id.index()].control
    }

    fn read_counter(
        &self,
        timer_id: GbaTimerId,
    ) -> u16 {
        self.channels[timer_id.index()].counter_value
    }

    fn write_counter(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        timer_id: GbaTimerId,
        counter_value: u16,
    ) -> Result<(), DolrusError> {
        self.channels[timer_id.index()].counter_value = counter_value;
        register_bank.write_visible_readback_halfword(timer_id.counter_register_offset(), counter_value);
        Ok(())
    }

    fn set_active_direct_timer(
        &mut self,
        timer_id: GbaTimerId,
        active: bool,
    ) {
        let timer_mask = timer_mask_for_index(timer_id.index());
        if active {
            self.active_direct_timer_mask |= timer_mask;
        } else {
            self.active_direct_timer_mask &= !timer_mask;
        }
    }

    fn cycles_until_next_active_direct_overflow(
        &self,
        timer_id: GbaTimerId,
    ) -> u32 {
        let channel_state = &self.channels[timer_id.index()];
        let prescaler_divider = channel_state.control.prescaler_divider();
        let timer_ticks_until_overflow = GBA_TIMER_OVERFLOW_MODULUS - u32::from(channel_state.counter_value);
        (prescaler_divider - channel_state.prescaler_cycle_remainder) + (timer_ticks_until_overflow - 1) * prescaler_divider
    }
}

const fn timer_mask_for_index(timer_index: usize) -> u8 {
    1u8 << timer_index
}

fn remaining_cycles_after_timer_tick_count(
    elapsed_cycles: u32,
    prescaler_divider: u32,
    prescaler_cycle_remainder_before_step: u32,
    elapsed_timer_tick_count: u32,
) -> u32 {
    let cycles_until_first_timer_tick = prescaler_divider - prescaler_cycle_remainder_before_step;
    let elapsed_cycles_until_timer_tick = cycles_until_first_timer_tick + (elapsed_timer_tick_count - 1) * prescaler_divider;

    elapsed_cycles.saturating_sub(elapsed_cycles_until_timer_tick)
}
