const APP_DESKTOP_CARGO_COMMAND_PREFIX: &str = "cargo run -q -p app-desktop --";

pub fn build_app_desktop_cargo_command_line(arguments: &[String]) -> String {
    build_app_desktop_cargo_command_line_from_tokens(
        arguments
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
    )
}

pub fn build_repo_gba_open_command_line(rom_query: &str) -> String {
    build_app_desktop_cargo_command_line_from_tokens(&["--open-game-library-gba-rom", rom_query])
}

pub fn build_repo_gba_multi_open_command_line(rom_queries: &[&str]) -> String {
    let mut command_arguments = Vec::with_capacity(rom_queries.len() * 2);
    for rom_query in rom_queries {
        command_arguments.push("--open-game-library-gba-rom");
        command_arguments.push(*rom_query);
    }

    build_app_desktop_cargo_command_line_from_tokens(&command_arguments)
}

fn build_app_desktop_cargo_command_line_from_tokens(arguments: &[&str]) -> String {
    if arguments.is_empty() {
        return APP_DESKTOP_CARGO_COMMAND_PREFIX.to_owned();
    }

    format!(
        "{APP_DESKTOP_CARGO_COMMAND_PREFIX} {}",
        arguments
            .iter()
            .map(|argument| format_command_argument(argument))
            .collect::<Vec<_>>()
            .join(" ")
    )
}

fn format_command_argument(argument: &str) -> String {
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
    use super::{build_app_desktop_cargo_command_line, build_repo_gba_multi_open_command_line, build_repo_gba_open_command_line};

    #[test]
    fn build_app_desktop_cargo_command_line_quotes_values_with_spaces() {
        let command_line = build_app_desktop_cargo_command_line(&[
            "--open-gba-rom-file".to_owned(),
            "C:\\roms\\Mario & Luigi.gba".to_owned(),
        ]);

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:\\roms\\Mario & Luigi.gba\""
        );
    }

    #[test]
    fn build_repo_gba_open_command_line_uses_the_exact_repo_file_name_query() {
        let command_line = build_repo_gba_open_command_line("Golden Sun.gba");

        assert_eq!(command_line, "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\"");
    }

    #[test]
    fn build_repo_gba_multi_open_command_line_repeats_the_open_flag_for_each_console() {
        let command_line = build_repo_gba_multi_open_command_line(&["Golden Sun.gba", "Metroid Fusion.gba"]);

        assert_eq!(
            command_line,
            "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\" --open-game-library-gba-rom \"Metroid Fusion.gba\""
        );
    }
}
