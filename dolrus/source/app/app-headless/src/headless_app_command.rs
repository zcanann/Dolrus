use common_errors::DolrusError;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessAppOutputDetail {
    SummaryOnly,
    DetailedReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HeadlessAppCommand {
    HelpRequested,
    RunGbaLinkedSession {
        configuration: HeadlessGbaLinkedSessionRunConfiguration,
        output_detail: HeadlessAppOutputDetail,
    },
}

impl HeadlessAppCommand {
    pub fn parse(arguments: &[String]) -> Result<Self, DolrusError> {
        let Some(first_argument) = arguments.first() else {
            return Ok(Self::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
            });
        };

        match first_argument.as_str() {
            "-h" | "--help" | "help" => Ok(Self::HelpRequested),
            "gba-linked-run" => Self::parse_gba_linked_run_arguments(&arguments[1..]),
            "gba-linked-step-batch" => Self::parse_gba_linked_step_batch_arguments(&arguments[1..]),
            _ if first_argument.starts_with('-') => Self::parse_gba_linked_run_arguments(arguments),
            _ => Err(DolrusError::new(format!("app-headless does not recognize command '{}'", first_argument))),
        }
    }

    pub fn help_text() -> String {
        let default_configuration = HeadlessGbaLinkedSessionRunConfiguration::default();
        let default_step_batch_configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1);

        format!(
            "Usage:\n  app-headless [gba-linked-run] [--session-id N] [--gba-count N] [--cycles-per-step N] [--completed-frame-publications N] [--detailed-report]\n  app-headless gba-linked-step-batch [--session-id N] [--gba-count N] [--cycles-per-step N] [--session-steps N] [--detailed-report]\n\nDefault frame-target run:\n  session id: {}\n  gba count: {}\n  cycles per step: {}\n  completed frame publications: {}\n\nDefault step batch:\n  session id: {}\n  gba count: {}\n  cycles per step: {}\n  session steps: {}\n\nDetailed reports append one line per completed-frame publication and serviced JoyBus host command, including a stable frame digest for diffing.\n\nNo command still runs the default single-GBA blank-frame probe through the owner-facing linked-session driver.",
            default_configuration.session_id().0,
            default_configuration.machine_count(),
            default_configuration.elapsed_cycles_per_step(),
            run_mode_target_description(&default_configuration, TargetArgumentKind::CompletedFramePublications),
            default_step_batch_configuration.session_id().0,
            default_step_batch_configuration.machine_count(),
            default_step_batch_configuration.elapsed_cycles_per_step(),
            run_mode_target_description(&default_step_batch_configuration, TargetArgumentKind::SessionSteps),
        )
    }

    fn parse_gba_linked_run_arguments(arguments: &[String]) -> Result<Self, DolrusError> {
        Self::parse_gba_linked_command_arguments(
            arguments,
            HeadlessGbaLinkedSessionRunConfiguration::default(),
            TargetArgumentKind::CompletedFramePublications,
        )
    }

    fn parse_gba_linked_step_batch_arguments(arguments: &[String]) -> Result<Self, DolrusError> {
        Self::parse_gba_linked_command_arguments(
            arguments,
            HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1),
            TargetArgumentKind::SessionSteps,
        )
    }

    fn parse_gba_linked_command_arguments(
        arguments: &[String],
        mut configuration: HeadlessGbaLinkedSessionRunConfiguration,
        target_argument_kind: TargetArgumentKind,
    ) -> Result<Self, DolrusError> {
        let mut argument_index = 0;
        let mut output_detail = HeadlessAppOutputDetail::SummaryOnly;

        while argument_index < arguments.len() {
            let flag = &arguments[argument_index];
            let value_index = argument_index + 1;

            match flag.as_str() {
                "-h" | "--help" => return Ok(Self::HelpRequested),
                "--detailed-report" => {
                    output_detail = HeadlessAppOutputDetail::DetailedReport;
                    argument_index += 1;
                }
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
                "--completed-frame-publications" if target_argument_kind == TargetArgumentKind::CompletedFramePublications => {
                    configuration = configuration.with_target_completed_frame_publication_count(parse_usize_argument(
                        arguments,
                        value_index,
                        "completed frame publication count",
                        "--completed-frame-publications",
                    )?);
                    argument_index += 2;
                }
                "--session-steps" if target_argument_kind == TargetArgumentKind::SessionSteps => {
                    configuration =
                        configuration.with_target_session_step_count(parse_usize_argument(arguments, value_index, "session step count", "--session-steps")?);
                    argument_index += 2;
                }
                _ => {
                    return Err(DolrusError::new(format!("app-headless does not recognize option '{}'", flag)));
                }
            }
        }

        Ok(Self::RunGbaLinkedSession { configuration, output_detail })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TargetArgumentKind {
    CompletedFramePublications,
    SessionSteps,
}

fn run_mode_target_description(
    configuration: &HeadlessGbaLinkedSessionRunConfiguration,
    target_argument_kind: TargetArgumentKind,
) -> usize {
    match (configuration.run_mode(), target_argument_kind) {
        (
            crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count,
            },
            TargetArgumentKind::CompletedFramePublications,
        ) => target_completed_frame_publication_count,
        (
            crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count },
            TargetArgumentKind::SessionSteps,
        ) => target_session_step_count,
        _ => 0,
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

    use super::{HeadlessAppCommand, HeadlessAppOutputDetail};
    use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

    #[test]
    fn parse_without_arguments_uses_the_default_gba_linked_run_configuration() {
        let command = HeadlessAppCommand::parse(&[]).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
            }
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
            "--detailed-report".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(SessionId(9))
                    .with_machine_count(2)
                    .with_elapsed_cycles_per_step(4096)
                    .with_target_completed_frame_publication_count(3),
                output_detail: HeadlessAppOutputDetail::DetailedReport,
            }
        );
    }

    #[test]
    fn parse_gba_linked_step_batch_command_accepts_explicit_configuration() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--session-id".to_owned(),
            "7".to_owned(),
            "--gba-count".to_owned(),
            "3".to_owned(),
            "--cycles-per-step".to_owned(),
            "0".to_owned(),
            "--session-steps".to_owned(),
            "5".to_owned(),
            "--detailed-report".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(SessionId(7))
                    .with_machine_count(3)
                    .with_elapsed_cycles_per_step(0)
                    .with_target_session_step_count(5),
                output_detail: HeadlessAppOutputDetail::DetailedReport,
            }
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

    #[test]
    fn parse_rejects_session_steps_without_the_step_batch_command() {
        let arguments = vec!["--session-steps".to_owned(), "2".to_owned()];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(error.message(), "app-headless does not recognize option '--session-steps'");
    }
}
