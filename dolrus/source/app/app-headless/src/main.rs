mod headless_app_command;
mod headless_gba_linked_session_driver;
mod headless_gba_linked_session_runner;

use common_errors::DolrusError;
use common_logging::initialize_logging;

use crate::headless_app_command::HeadlessAppCommand;
use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunMode, run_gba_linked_session_on_emulation_thread};

fn main() {
    let _logging_was_initialized = initialize_logging();

    match run_headless_app() {
        Ok(Some(summary_line)) => println!("{summary_line}"),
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
            let run_mode = configuration.run_mode();
            let run_summary = run_gba_linked_session_on_emulation_thread(configuration)?;

            Ok(Some(format_run_summary(
                run_mode,
                run_summary.attached_console_count(),
                run_summary.completed_frame_publication_count(),
                run_summary.serviced_joybus_command_count(),
                run_summary.session_step_count(),
                run_summary.first_frame_index(),
                run_summary.last_frame_index(),
                run_summary.first_frame_captured_scanline_count(),
            )))
        }
    }
}

fn format_run_summary(
    run_mode: HeadlessGbaLinkedSessionRunMode,
    attached_console_count: usize,
    completed_frame_publication_count: usize,
    serviced_joybus_command_count: usize,
    session_step_count: usize,
    first_frame_index: Option<u64>,
    last_frame_index: Option<u64>,
    first_frame_captured_scanline_count: Option<u16>,
) -> String {
    let run_label = match run_mode {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount { .. } => "Dolrus headless linked-session run completed",
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { .. } => "Dolrus headless linked-session step batch completed",
    };

    format!(
        "{}. GBA consoles: {}. Published frames: {}. Serviced JoyBus commands: {}. Session steps: {}. First frame index: {}. Last frame index: {}. First frame scanlines: {}.",
        run_label,
        attached_console_count,
        completed_frame_publication_count,
        serviced_joybus_command_count,
        session_step_count,
        format_optional_u64(first_frame_index),
        format_optional_u64(last_frame_index),
        format_optional_u16(first_frame_captured_scanline_count),
    )
}

fn format_optional_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn format_optional_u16(value: Option<u16>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}
