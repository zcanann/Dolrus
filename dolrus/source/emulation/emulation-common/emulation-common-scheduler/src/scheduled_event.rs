use common_types::clock_ticks::ClockTicks;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScheduledEvent {
    pub event_id: u64,
    pub deadline_ticks: ClockTicks,
}
