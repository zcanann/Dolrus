use common_errors::DolrusError;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HeadlessAppCommand {
    HelpRequested,
    RunGbaLinkedSession(HeadlessGbaLinkedSessionRunConfiguration),
}

impl HeadlessAppCommand {
    pub fn parse(arguments: &[String]) -> Result<Self, DolrusError> {
        let Some(first_argument) = arguments.first() else {
            return Ok(Self::RunGbaLinkedSession(HeadlessGbaLinkedSessionRunConfiguration::default()));
        };

        match first_argument.as_str() {
            "-h" | "--help" | "help" => Ok(Self::HelpRequested),
            "gba-linked-run" => Self::parse_gba_linked_run_arguments(&arguments[1..]),
            _ if first_argument.starts_with('-') => Self::parse_gba_linked_run_arguments(arguments),
            _ => Err(DolrusError::new(format!("app-headless does not recognize command '{}'", first_argument))),
        }
    }

    pub fn help_text() -> String {
        let default_configuration = HeadlessGbaLinkedSessionRunConfiguration::default();

        format!(
            "Usage:\n  app-headless [gba-linked-run] [--session-id N] [--gba-count N] [--cycles-per-step N] [--completed-frame-publications N]\n\nDefault run:\n  session id: {}\n  gba count: {}\n  cycles per step: {}\n  completed frame publications: {}\n\nNo command still runs the default single-GBA blank-frame probe through the owner-facing linked-session driver.",
            default_configuration.session_id().0,
            default_configuration.machine_count(),
            default_configuration.elapsed_cycles_per_step(),
            default_configuration.target_completed_frame_publication_count(),
        )
    }

    fn parse_gba_linked_run_arguments(arguments: &[String]) -> Result<Self, DolrusError> {
        let mut configuration = HeadlessGbaLinkedSessionRunConfiguration::default();
        let mut argument_index = 0;

        while argument_index < arguments.len() {
            let flag = &arguments[argument_index];
            let value_index = argument_index + 1;

            match flag.as_str() {
                "-h" | "--help" => return Ok(Self::HelpRequested),
                "--session-id" => {
                    configuration = configuration.with_session_id(SessionId(parse_u64_argument(arguments, value_index, "session id", "--session-id")?));
                    argument_index += 2;
                }
                "--gba-count" => {
                    configuration = configuration.with_machine_count(parse_usize_argument(arguments, value_index, "GBA count", "--gba-count")?);
                    argument_index += 2;
                }
                "--cycles-per-step" => {
                    configuration =
                        configuration.with_elapsed_cycles_per_step(parse_u32_argument(arguments, value_index, "cycles per step", "--cycles-per-step")?);
                    argument_index += 2;
                }
                "--completed-frame-publications" => {
                    configuration = configuration.with_target_completed_frame_publication_count(parse_usize_argument(
                        arguments,
                        value_index,
                        "completed frame publication count",
                        "--completed-frame-publications",
                    )?);
                    argument_index += 2;
                }
                _ => {
                    return Err(DolrusError::new(format!("app-headless does not recognize option '{}'", flag)));
                }
            }
        }

        Ok(Self::RunGbaLinkedSession(configuration))
    }
}

fn parse_u64_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<u64, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    raw_value
        .parse::<u64>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

fn parse_u32_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<u32, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    raw_value
        .parse::<u32>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

fn parse_usize_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<usize, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    raw_value
        .parse::<usize>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

#[cfg(test)]
mod tests {
    use emulation_session_types::SessionId;

    use super::HeadlessAppCommand;
    use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

    #[test]
    fn parse_without_arguments_uses_the_default_gba_linked_run_configuration() {
        let command = HeadlessAppCommand::parse(&[]).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession(HeadlessGbaLinkedSessionRunConfiguration::default())
        );
    }

    #[test]
    fn parse_gba_linked_run_command_accepts_explicit_configuration() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--session-id".to_owned(),
            "9".to_owned(),
            "--gba-count".to_owned(),
            "2".to_owned(),
            "--cycles-per-step".to_owned(),
            "4096".to_owned(),
            "--completed-frame-publications".to_owned(),
            "3".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(SessionId(9))
                    .with_machine_count(2)
                    .with_elapsed_cycles_per_step(4096)
                    .with_target_completed_frame_publication_count(3)
            )
        );
    }

    #[test]
    fn parse_help_flag_returns_help_requested() {
        let arguments = vec!["--help".to_owned()];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(command, HeadlessAppCommand::HelpRequested);
    }

    #[test]
    fn parse_rejects_unknown_options() {
        let arguments = vec!["--unknown-option".to_owned()];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(error.message(), "app-headless does not recognize option '--unknown-option'");
    }
}
