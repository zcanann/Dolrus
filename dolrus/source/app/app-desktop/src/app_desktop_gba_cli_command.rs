use crate::app_desktop_command_line::build_command_line_from_tokens;

pub fn build_app_desktop_cargo_command_line(arguments: &[String]) -> String {
    build_app_desktop_cargo_command_line_from_tokens(arguments.iter().map(String::as_str))
}

pub fn build_repo_gba_open_command_line(rom_query: &str) -> String {
    build_app_desktop_cargo_command_line_from_tokens(["--open-game-library-gba-rom", rom_query].into_iter())
}

pub fn build_repo_gba_multi_open_command_line(rom_queries: &[&str]) -> String {
    let mut command_arguments = Vec::with_capacity(rom_queries.len() * 2);
    for rom_query in rom_queries {
        command_arguments.push("--open-game-library-gba-rom");
        command_arguments.push(*rom_query);
    }

    build_app_desktop_cargo_command_line_from_tokens(command_arguments.into_iter())
}

fn build_app_desktop_cargo_command_line_from_tokens<'command_line, CommandLineTokens>(arguments: CommandLineTokens) -> String
where
    CommandLineTokens: IntoIterator<Item = &'command_line str>,
{
    build_command_line_from_tokens(
        ["cargo", "run", "-q", "-p", "app-desktop", "--"]
            .into_iter()
            .chain(arguments),
    )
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
