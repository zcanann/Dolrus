use common_types::clock_ticks::ClockTicks;

use crate::scheduled_event::ScheduledEvent;

#[derive(Debug, Default)]
pub struct SchedulerState {
    current_ticks: ClockTicks,
    scheduled_events: Vec<ScheduledEvent>,
}

impl SchedulerState {
    pub fn current_ticks(&self) -> ClockTicks {
        self.current_ticks
    }

    pub fn advance_to(
        &mut self,
        target_ticks: ClockTicks,
    ) {
        self.current_ticks = target_ticks;
    }

    pub fn push_event(
        &mut self,
        scheduled_event: ScheduledEvent,
    ) {
        self.scheduled_events.push(scheduled_event);
        self.scheduled_events.sort_by_key(|event| event.deadline_ticks);
    }

    pub fn pending_events(&self) -> &[ScheduledEvent] {
        &self.scheduled_events
    }
}
