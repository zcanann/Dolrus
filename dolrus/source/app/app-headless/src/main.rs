mod headless_app_command;
mod headless_gba_linked_session_driver;
mod headless_gba_linked_session_runner;

use common_errors::DolrusError;
use common_logging::initialize_logging;
use emulation_common_scheduler::SchedulerState;

use crate::headless_app_command::HeadlessAppCommand;
use crate::headless_gba_linked_session_runner::run_gba_linked_session_on_emulation_thread;

fn main() {
    let _logging_was_initialized = initialize_logging();
    let scheduler_state = SchedulerState::default();

    match run_headless_app() {
        Ok(Some(summary_line)) => {
            println!("{} Pending events: {}.", summary_line, scheduler_state.pending_events().len(),);
        }
        Ok(None) => {}
        Err(error) => {
            eprintln!("Dolrus headless run failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_headless_app() -> Result<Option<String>, DolrusError> {
    match HeadlessAppCommand::parse(&std::env::args().skip(1).collect::<Vec<_>>())? {
        HeadlessAppCommand::HelpRequested => {
            println!("{}", HeadlessAppCommand::help_text());
            Ok(None)
        }
        HeadlessAppCommand::RunGbaLinkedSession(configuration) => {
            let run_summary = run_gba_linked_session_on_emulation_thread(configuration)?;

            Ok(Some(format!(
                "Dolrus headless linked-session run completed. GBA consoles: {}. Published frames: {}. Serviced JoyBus commands: {}. Session steps: {}. First frame index: {}. Last frame index: {}. First frame scanlines: {}.",
                run_summary.attached_console_count(),
                run_summary.completed_frame_publication_count(),
                run_summary.serviced_joybus_command_count(),
                run_summary.session_step_count(),
                format_optional_u64(run_summary.first_frame_index()),
                format_optional_u64(run_summary.last_frame_index()),
                format_optional_u16(run_summary.first_frame_captured_scanline_count()),
            )))
        }
    }
}

fn format_optional_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn format_optional_u16(value: Option<u16>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}
