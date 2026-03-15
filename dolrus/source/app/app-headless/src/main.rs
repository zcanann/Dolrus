mod headless_app_command;
mod headless_gba_linked_session_driver;
mod headless_gba_linked_session_output_formatter;
mod headless_gba_linked_session_runner;

use common_errors::DolrusError;
use common_logging::initialize_logging;

use crate::headless_app_command::HeadlessAppCommand;
use crate::headless_gba_linked_session_output_formatter::format_gba_linked_session_run_output;
use crate::headless_gba_linked_session_runner::run_gba_linked_session_on_emulation_thread;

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
        HeadlessAppCommand::RunGbaLinkedSession { configuration, output_detail } => {
            let run_mode = configuration.run_mode();
            let run_outcome = run_gba_linked_session_on_emulation_thread(configuration)?;

            Ok(Some(format_gba_linked_session_run_output(run_mode, output_detail, &run_outcome)))
        }
    }
}
