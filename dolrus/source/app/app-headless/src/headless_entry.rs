use crate::boot_smoke_command::{run_boot_smoke_command, usage_text};
use crate::execution_diagnostic_command::run_execution_diagnostic_command;
use crate::gba_effect_graph_audit_command::run_gba_effect_graph_audit_command;
use anyhow::{Result, bail};

pub fn run_app_headless(arguments: impl IntoIterator<Item = String>) -> Result<()> {
    let mut arguments = arguments.into_iter();
    let Some(command_name) = arguments.next() else {
        println!("{}", app_headless_usage_text());
        return Ok(());
    };

    match command_name.as_str() {
        "gba-boot-smoke" => run_boot_smoke_command(arguments),
        "gba-exec-diagnostic" => run_execution_diagnostic_command(arguments),
        "gba-effect-graph-audit" => run_gba_effect_graph_audit_command(arguments),
        "--help" | "-h" => {
            println!("{}", app_headless_usage_text());
            Ok(())
        }
        other => bail!("Unsupported app-headless command: {other}\n{}", app_headless_usage_text()),
    }
}

fn app_headless_usage_text() -> String {
    format!(
        "Usage: app-headless <command> [arguments]\n\nCommands:\n  gba-boot-smoke\n  gba-exec-diagnostic\n  gba-effect-graph-audit\n\n{}\n{}",
        usage_text(),
        "Usage: app-headless gba-effect-graph-audit --rom <path> [--max-bytes <count>] [--arm-seed <address>] [--thumb-seed <address>] [--json-out <path>]"
    )
}
