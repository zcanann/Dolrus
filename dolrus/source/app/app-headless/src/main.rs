mod headless_gba_linked_session_driver;

use std::thread;

use common_errors::DolrusError;
use common_logging::initialize_logging;
use emulation_common_scheduler::SchedulerState;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;

const GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
const HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES: usize = 8 * 1024 * 1024;

fn main() {
    let _logging_was_initialized = initialize_logging();
    let scheduler_state = SchedulerState::default();

    match run_blank_gba_frame_probe_on_emulation_thread() {
        Ok((
            attached_console_count,
            completed_frame_publication_count,
            serviced_joybus_command_count,
            session_step_count,
            first_frame_index,
            first_frame_captured_scanline_count,
        )) => {
            println!(
                "Dolrus headless scaffold is ready. Pending events: {}. GBA consoles: {}. Published frames: {}. Serviced JoyBus commands: {}. Session steps: {}. First frame index: {}. Captured scanlines: {}.",
                scheduler_state.pending_events().len(),
                attached_console_count,
                completed_frame_publication_count,
                serviced_joybus_command_count,
                session_step_count,
                first_frame_index,
                first_frame_captured_scanline_count,
            );
        }
        Err(error) => {
            eprintln!("Dolrus headless probe failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_blank_gba_frame_probe_on_emulation_thread() -> Result<(usize, usize, usize, usize, u64, u16), DolrusError> {
    let probe_thread = thread::Builder::new()
        .name("app-headless-gba-probe".to_owned())
        .stack_size(HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES)
        .spawn(run_blank_gba_frame_probe)
        .map_err(|error| DolrusError::new(format!("app-headless could not start the GBA probe thread: {error}")))?;

    probe_thread.join().map_err(join_panic_to_dolrus_error)?
}

fn run_blank_gba_frame_probe() -> Result<(usize, usize, usize, usize, u64, u16), DolrusError> {
    let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1)?;
    let run_report = linked_session_driver.run_until_completed_frame_publication_count(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT, 1)?;
    let first_completed_frame_publication = run_report
        .completed_frame_publications()
        .first()
        .ok_or_else(|| DolrusError::new("app-headless expected a completed GBA frame publication after stepping through one blank frame"))?;

    Ok((
        linked_session_driver
            .linked_session()
            .topology_summary()
            .console_handles()
            .len(),
        run_report.completed_frame_publication_count(),
        run_report.serviced_joybus_command_count(),
        run_report.session_step_count(),
        first_completed_frame_publication
            .completed_frame()
            .frame_index()
            .0,
        first_completed_frame_publication
            .completed_frame()
            .visible_frame()
            .captured_scanline_count(),
    ))
}

fn join_panic_to_dolrus_error(panic_payload: Box<dyn std::any::Any + Send>) -> DolrusError {
    if let Some(panic_message) = panic_payload.downcast_ref::<String>() {
        return DolrusError::new(format!("app-headless GBA probe thread panicked: {panic_message}"));
    }
    if let Some(panic_message) = panic_payload.downcast_ref::<&str>() {
        return DolrusError::new(format!("app-headless GBA probe thread panicked: {panic_message}"));
    }

    DolrusError::new("app-headless GBA probe thread panicked with a non-string payload")
}
