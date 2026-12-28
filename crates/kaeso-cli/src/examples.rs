use clap::Command;

use crate::i18n::tr;

// What people type most, shown under each command's help. Names and values are the docs'
// examples, so they read the same in every language.
const EXAMPLES: &[(&str, &[&str])] = &[
    (
        "login",
        &[
            "kaeso login --instance kaeso.example.com",
            "kaeso login --device",
        ],
    ),
    (
        "key create",
        &[
            "kaeso key create \"CI deploys\" --project Checkout --expires 30",
            "kaeso key create \"Batch jobs\" --models gpt-5.6,claude-sonnet-5-5 --allowed-networks 192.0.2.0/24",
        ],
    ),
    (
        "key archive",
        &["kaeso key archive \"CI deploys\" --project Checkout --yes"],
    ),
    (
        "limit create",
        &[
            "kaeso limit create --project Checkout --kind spend_budget --amount 50 --period month",
            "kaeso limit create --project Checkout --kind request_budget --amount 200 --period session",
            "kaeso limit create --group Engineers --each-member true --kind spend_budget --amount 20 --period day",
        ],
    ),
    (
        "request list",
        &[
            "kaeso request list --project Checkout --failed true --from 2026-12-21T00:00:00Z",
            "kaeso request list --project Checkout --model claude-sonnet-5-5 --limit 20 --json",
        ],
    ),
    (
        "request follow",
        &["kaeso request follow --project Checkout --failed true"],
    ),
    (
        "usage today",
        &["kaeso usage today", "kaeso usage today --project Checkout"],
    ),
    (
        "usage split",
        &["kaeso usage split --by project --top 5 --top-by cost"],
    ),
    (
        "usage show",
        &[
            "kaeso usage show --from 2026-12-01 --by model",
            "kaeso usage show --project Checkout --from 2026-12-20 --by key",
        ],
    ),
    (
        "session stop",
        &["kaeso session stop 7f3c2a90 --project Checkout"],
    ),
    (
        "price set",
        &[
            "kaeso price set anthropic --project Checkout --model claude-sonnet-5-5 --input 2.70 --output 13.50",
            "kaeso price set openai --project Checkout --percent 80",
        ],
    ),
    (
        "api",
        &[
            "kaeso api GET me",
            "kaeso api POST orgs/org_01jx7n4t2b8k5m3c9q6w0d1f4h/projects --body '{\"name\": \"Checkout\"}'",
        ],
    ),
];

pub fn apply(root: Command) -> Command {
    EXAMPLES
        .iter()
        .fold(root, |root, (path, lines)| with(root, path, lines))
}

fn with(command: Command, path: &str, lines: &[&str]) -> Command {
    match path.split_once(' ') {
        Some((first, rest)) => command.mut_subcommand(first, |inner| with(inner, rest, lines)),
        None => command.mut_subcommand(path, |cmd| {
            let head = tr!("Examples:", "Beispiele:", "示例：");
            let shown: Vec<String> = lines.iter().map(|l| format!("  {l}")).collect();
            cmd.after_help(format!("{head}\n{}", shown.join("\n")))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // An example that no longer parses would teach people a command that fails.
    #[test]
    fn every_example_names_a_command_and_parses() {
        let root = crate::cli::build();
        for (path, lines) in EXAMPLES {
            let mut at = &root;
            for part in path.split(' ') {
                at = at
                    .find_subcommand(part)
                    .unwrap_or_else(|| panic!("no command {path}"));
            }
            assert!(at.get_after_help().is_some(), "{path}");
            for line in *lines {
                let words = shell_words(line);
                let parsed = crate::cli::build().try_get_matches_from(&words);
                assert!(parsed.is_ok(), "{line}: {:?}", parsed.err());
            }
        }
    }

    fn shell_words(line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word = String::new();
        let mut quote = None;
        for c in line.chars() {
            match (quote, c) {
                (None, '"' | '\'') => quote = Some(c),
                (Some(q), c) if c == q => quote = None,
                (None, ' ') => {
                    if !word.is_empty() {
                        words.push(std::mem::take(&mut word));
                    }
                }
                (_, c) => word.push(c),
            }
        }
        words.push(word);
        words
    }
}
