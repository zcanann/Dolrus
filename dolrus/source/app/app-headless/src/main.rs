use anyhow::Result;

const APP_HEADLESS_COMMAND_STACK_SIZE: usize = 32 * 1024 * 1024;

fn main() -> Result<()> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    std::thread::Builder::new()
        .name("app-headless-command".to_string())
        .stack_size(APP_HEADLESS_COMMAND_STACK_SIZE)
        .spawn(move || app_headless::run_app_headless(arguments))?
        .join()
        .unwrap_or_else(|panic_payload| std::panic::resume_unwind(panic_payload))
}
