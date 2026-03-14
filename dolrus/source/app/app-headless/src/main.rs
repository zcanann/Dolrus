use common_logging::logging_runtime::initialize_logging;
use emulation_common_scheduler::scheduler_state::SchedulerState;

fn main() {
    let _logging_was_initialized = initialize_logging();
    let scheduler_state = SchedulerState::default();
    println!(
        "Dolrus headless scaffold is ready. Pending events: {}",
        scheduler_state.pending_events().len()
    );
}
