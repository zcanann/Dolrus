pub(crate) fn build_command_line(
    command_program: &str,
    command_arguments: &[String],
) -> String {
    build_command_line_from_tokens(std::iter::once(command_program).chain(command_arguments.iter().map(String::as_str)))
}

pub(crate) fn build_command_line_from_tokens<'command_line, CommandLineTokens>(command_line_tokens: CommandLineTokens) -> String
where
    CommandLineTokens: IntoIterator<Item = &'command_line str>,
{
    command_line_tokens
        .into_iter()
        .map(format_command_argument)
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn format_command_argument(argument: &str) -> String {
    if !argument.is_empty()
        && argument
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '/' | '\\' | ':' | '='))
    {
        return argument.to_owned();
    }

    format!("\"{}\"", argument.replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::{build_command_line, build_command_line_from_tokens, format_command_argument};

    #[test]
    fn format_command_argument_quotes_shell_sensitive_values() {
        assert_eq!(format_command_argument("C:\\roms\\Mario & Luigi.gba"), "\"C:\\roms\\Mario & Luigi.gba\"");
        assert_eq!(format_command_argument(""), "\"\"");
        assert_eq!(format_command_argument("gba-linked-run"), "gba-linked-run");
    }

    #[test]
    fn build_command_line_quotes_program_and_arguments_when_needed() {
        let command_line = build_command_line(
            "C:/Projects/Dolrus/dolrus/target/debug/app desktop.exe",
            &[
                "--view-gba-bitmap-file".to_owned(),
                "C:/Projects/Dolrus/captures/app desktop session.bmp".to_owned(),
            ],
        );

        assert_eq!(
            command_line,
            "\"C:/Projects/Dolrus/dolrus/target/debug/app desktop.exe\" --view-gba-bitmap-file \"C:/Projects/Dolrus/captures/app desktop session.bmp\""
        );
    }

    #[test]
    fn build_command_line_from_tokens_handles_borrowed_token_sequences() {
        let command_line = build_command_line_from_tokens(
            [
                "cargo",
                "run",
                "-q",
                "-p",
                "app-desktop",
                "--",
                "--open-game-library-gba-rom",
                "Golden Sun.gba",
            ]
            .into_iter(),
        );

        assert_eq!(command_line, "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"");
    }
}
