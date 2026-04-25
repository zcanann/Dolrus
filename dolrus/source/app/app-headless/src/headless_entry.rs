use crate::boot_smoke_command::{run_boot_smoke_command, usage_text};
use crate::execution_diagnostic_command::run_execution_diagnostic_command;
use anyhow::{Result, bail};

pub fn run_app_headless(arguments: impl IntoIterator<Item = String>) -> Result<()> {
    let mut arguments = arguments.into_iter();
    let Some(command_name) = arguments.next() else {
        println!("{}", usage_text());
        return Ok(());
    };

    match command_name.as_str() {
        "gba-boot-smoke" => run_boot_smoke_command(arguments),
        "gba-exec-diagnostic" => run_execution_diagnostic_command(arguments),
        "--help" | "-h" => {
            println!("{}", usage_text());
            Ok(())
        }
        other => bail!("Unsupported app-headless command: {other}\n{}", usage_text()),
    }
}
