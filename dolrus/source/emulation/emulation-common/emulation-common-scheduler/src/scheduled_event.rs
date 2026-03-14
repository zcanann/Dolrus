use common_types::ClockTicks;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScheduledEvent {
    pub event_id: u64,
    pub deadline_ticks: ClockTicks,
}
