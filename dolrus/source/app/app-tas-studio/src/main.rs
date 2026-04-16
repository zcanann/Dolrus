use std::io::{self, Write};

use app_tas_studio::show_app_tas_studio_main_window_in_native_window;
use common_errors::DolrusError;

const APP_TAS_STUDIO_HELP_TEXT: &str = "\
Usage: app-tas-studio [--help]

Opens the Dolrus TAS Studio desktop workspace.

`app-desktop` owns browse/open launcher flows.
`app-headless` owns non-GUI execution.";

fn main() {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let mut standard_output = io::stdout();

    match run_app_tas_studio(&arguments, &mut standard_output) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("Dolrus TAS Studio run failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_app_tas_studio<OutputWriter>(
    arguments: &[String],
    output_writer: &mut OutputWriter,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
{
    if arguments.is_empty() {
        let working_directory =
            std::env::current_dir().map_err(|error| DolrusError::new(format!("app-tas-studio could not determine the current working directory: {error}")))?;
        return show_app_tas_studio_main_window_in_native_window(&working_directory);
    }

    if arguments.len() == 1 && matches!(arguments[0].as_str(), "--help" | "-h") {
        return write_output(output_writer, APP_TAS_STUDIO_HELP_TEXT);
    }

    Err(DolrusError::new(format!(
        "app-tas-studio does not accept CLI launch arguments: {}. Use `app-desktop` for browse/open launching or `app-headless` for non-GUI execution.",
        arguments.join(" ")
    )))
}

fn write_output<OutputWriter>(
    output_writer: &mut OutputWriter,
    output: &str,
) -> Result<(), DolrusError>
where
    OutputWriter: Write,
{
    output_writer
        .write_all(output.as_bytes())
        .map_err(|error| DolrusError::new(format!("app-tas-studio could not write output: {error}")))
}

#[cfg(test)]
mod tests {
    use super::run_app_tas_studio;

    #[test]
    fn writes_help_text_for_the_help_flag() {
        let mut output = Vec::new();

        run_app_tas_studio(&["--help".to_owned()], &mut output).unwrap();

        let rendered_output = String::from_utf8(output).unwrap();
        assert!(rendered_output.contains("Usage: app-tas-studio [--help]"));
        assert!(rendered_output.contains("`app-headless` owns non-GUI execution."));
    }

    #[test]
    fn rejects_desktop_launcher_arguments() {
        let mut output = Vec::new();
        let error = run_app_tas_studio(
            &[
                "--open-game-library-gba-rom".to_owned(),
                "Golden Sun.gba".to_owned(),
            ],
            &mut output,
        )
        .unwrap_err();

        assert!(error.message().contains("does not accept CLI launch arguments"));
        assert!(
            error
                .message()
                .contains("Use `app-desktop` for browse/open launching")
        );
    }
}
