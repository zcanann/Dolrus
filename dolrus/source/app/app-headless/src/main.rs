use anyhow::Result;

fn main() -> Result<()> {
    app_headless::run_app_headless(std::env::args().skip(1))
}
