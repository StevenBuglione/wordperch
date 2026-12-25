use clap::{Arg, Command, CommandFactory as _};
use wordperch_manager_api::Exit;

use crate::args::Line;

const GUIDE: &str = include_str!("skill.md");

fn option(option: &Arg) -> String {
    let value = option
        .get_value_names()
        .filter(|_| option.get_action().takes_values())
        .and_then(|names| names.first())
        .map(|name| format!("<{name}>"));
    let long = option.get_long().map(|name| format!("--{name}"));
    let words: Vec<String> = long.into_iter().chain(value).collect();
    let help = option.get_help().map_or_else(String::new, ToString::to_string);
    format!("- `{}`: {help}.", words.join(" "))
}

fn command(parent: &str, command: &Command) -> String {
    let about = command.get_about().map_or_else(String::new, ToString::to_string);
    let options: Vec<String> = command
        .get_arguments()
        .filter(|option| !option.is_hide_set() && !option.is_global_set())
        .map(option)
        .collect();
    let text = format!(
        "### `{parent} {}`\n\n{about}.\n\n{}",
        command.get_name(),
        options.join("\n")
    );
    let within = format!("{parent} {}", command.get_name());
    std::iter::once(text.trim_end().to_owned())
        .chain(command.get_subcommands().map(|inner| self::command(&within, inner)))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn commands() -> String {
    let line = Line::command();
    let shown: Vec<String> = line
        .get_subcommands()
        .filter(|command| !command.is_hide_set())
        .map(|shown| command("wordperch", shown))
        .collect();
    shown.join("\n\n")
}

fn statuses() -> String {
    let rows: Vec<String> = Exit::ALL
        .iter()
        .map(|exit| format!("| {} | {} |", exit.status(), exit.meaning()))
        .collect();
    rows.join("\n")
}

pub(crate) fn text() -> String {
    GUIDE
        .replace("{commands}", &commands())
        .replace("{statuses}", &statuses())
        .trim_end()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    #[test]
    fn every_command_and_option_is_in_the_skill() {
        let text = text();
        for command in Line::command().get_subcommands() {
            let heading = format!("### `wordperch {}`", command.get_name());
            assert_eq!(text.contains(&heading), !command.is_hide_set(), "{heading}");
            for option in command.get_arguments().filter_map(|option| option.get_long()) {
                assert!(
                    command.is_hide_set() || text.contains(&format!("--{option}")),
                    "{option}"
                );
            }
        }
        assert!(!text.contains('{') || text.contains("{\""), "a gap was left open");
    }

    #[test]
    fn every_command_the_skill_shows_can_be_run() {
        let text = text();
        let shown: Vec<&str> = text
            .lines()
            .filter_map(|line| line.trim_start_matches("./").strip_prefix("wordperch "))
            .collect();
        assert!(shown.len() > 5, "{shown:?}");
        for words in shown {
            let words = words
                .replace("<bundle>", "x.tar")
                .replace("<folder>", "/books")
                .replace("<number>", "7")
                .replace("<https address>", "https://books.example.com");
            let line = Line::try_parse_from(std::iter::once("wordperch").chain(words.split_whitespace()));
            assert!(line.is_ok(), "{words}");
        }
    }
}
