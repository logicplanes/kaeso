use std::fmt;
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

const MAX_NAME: usize = 32;
const LOG_LINES: u32 = 1000;

// The kaeso command's own rule for an install's name. A service's name keeps it too, and since neither starts with a
// hyphen, none can become an option of the command.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAName;

impl fmt::Display for NotAName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a name has 1 to {MAX_NAME} lowercase letters, digits and hyphens"
        )
    }
}

impl TryFrom<String> for Name {
    type Error = NotAName;

    fn try_from(name: String) -> Result<Self, NotAName> {
        let fits = !name.is_empty()
            && name.len() <= MAX_NAME
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !name.starts_with('-')
            && !name.ends_with('-');
        if fits { Ok(Self(name)) } else { Err(NotAName) }
    }
}

impl From<Name> for String {
    fn from(name: Name) -> Self {
        name.0
    }
}

impl Name {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// Everything the app ever asks of the kaeso command. No request carries a path, an argument or a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Check,
    List,
    Up {
        name: Name,
        port: Option<NonZeroU16>,
        local_servers: bool,
    },
    // Unlike `Up` it makes no new install when this one is gone.
    Start {
        name: Name,
    },
    Down {
        name: Name,
    },
    Restart {
        name: Name,
    },
    Update {
        name: Name,
        steps_read: bool,
    },
    // Whether the install reaches servers on this computer.
    LocalServers {
        name: Name,
        on: bool,
    },
    Remove {
        name: Name,
    },
    Logs {
        name: Name,
        service: Option<Name>,
    },
}

impl Request {
    // The requests that change an install tell what they do line by line, and end when their input closes.
    pub const fn tells(&self) -> bool {
        !matches!(self, Self::Check | Self::List | Self::Logs { .. })
    }

    pub fn arguments(&self) -> Vec<String> {
        let mut all = vec!["--json".to_owned()];
        if self.tells() {
            all.push("--events".to_owned());
        }
        let on = |name: &Name| ["--instance".to_owned(), name.to_string()];
        let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect();
        let rest: Vec<String> = match self {
            Self::Check => words(&["local", "check"]),
            Self::List => words(&["local", "list"]),
            // Without `--no-use` the person's next `kaeso` command in a terminal would go to this install instead.
            Self::Up {
                name,
                port,
                local_servers,
            } => {
                let mut up = words(&["up", name.as_str(), "--no-open", "--no-use"]);
                if let Some(port) = port {
                    up.extend(["--port".to_owned(), port.to_string()]);
                }
                if *local_servers {
                    up.push("--local-servers".to_owned());
                }
                up
            }
            Self::Start { name } => {
                all.extend(on(name));
                words(&["up", "--no-open", "--no-use"])
            }
            Self::Down { name } => {
                all.extend(on(name));
                words(&["down"])
            }
            Self::Restart { name } => {
                all.extend(on(name));
                words(&["restart"])
            }
            Self::Update { name, steps_read } => {
                all.extend(on(name));
                if *steps_read {
                    words(&["update", "--yes"])
                } else {
                    words(&["update"])
                }
            }
            Self::LocalServers { name, on: access } => {
                all.extend(on(name));
                words(&["local", "servers", if *access { "on" } else { "off" }])
            }
            Self::Remove { name } => words(&["local", "remove", name.as_str(), "--yes"]),
            Self::Logs { name, service } => {
                all.extend(on(name));
                let mut logs = words(&["logs"]);
                logs.extend(service.as_ref().map(ToString::to_string));
                logs.extend([
                    "--follow".to_owned(),
                    "--timestamps".to_owned(),
                    "--tail".to_owned(),
                    LOG_LINES.to_string(),
                ]);
                logs
            }
        };
        all.extend(rest);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: &str) -> Name {
        Name::try_from(name.to_owned()).unwrap()
    }

    #[test]
    fn a_name_is_what_the_command_takes_as_one_and_never_an_option_or_a_path() {
        for fits in ["local", "work", "test-2", "a", "1", &"a".repeat(32)] {
            assert_eq!(
                Name::try_from(fits.to_owned()).map(String::from).as_deref(),
                Ok(fits)
            );
        }
        for not in [
            "",
            "Work",
            "a b",
            "-a",
            "--yes",
            "a-",
            "a_b",
            "ü",
            "../a",
            "a/b",
            "a\\b",
            "a\n",
            "a\0",
            &"a".repeat(33),
        ] {
            assert_eq!(Name::try_from(not.to_owned()), Err(NotAName), "{not:?}");
            assert!(serde_json::from_value::<Name>(serde_json::json!(not)).is_err());
        }
    }

    fn line(request: &Request) -> String {
        request.arguments().join(" ")
    }

    #[test]
    fn each_request_is_one_fixed_command() {
        let local = || name("local");
        for (request, expected) in [
            (Request::Check, "--json local check"),
            (Request::List, "--json local list"),
            (
                Request::Up {
                    name: local(),
                    port: None,
                    local_servers: false,
                },
                "--json --events up local --no-open --no-use",
            ),
            (
                Request::Up {
                    name: name("work"),
                    port: NonZeroU16::new(8081),
                    local_servers: true,
                },
                "--json --events up work --no-open --no-use --port 8081 --local-servers",
            ),
            (
                Request::Start { name: local() },
                "--json --events --instance local up --no-open --no-use",
            ),
            (
                Request::Down { name: local() },
                "--json --events --instance local down",
            ),
            (
                Request::Restart { name: local() },
                "--json --events --instance local restart",
            ),
            (
                Request::Update {
                    name: local(),
                    steps_read: false,
                },
                "--json --events --instance local update",
            ),
            (
                Request::Update {
                    name: local(),
                    steps_read: true,
                },
                "--json --events --instance local update --yes",
            ),
            (
                Request::LocalServers {
                    name: local(),
                    on: true,
                },
                "--json --events --instance local local servers on",
            ),
            (
                Request::LocalServers {
                    name: local(),
                    on: false,
                },
                "--json --events --instance local local servers off",
            ),
            (
                Request::Remove { name: local() },
                "--json --events local remove local --yes",
            ),
            (
                Request::Logs {
                    name: local(),
                    service: None,
                },
                "--json --instance local logs --follow --timestamps --tail 1000",
            ),
            (
                Request::Logs {
                    name: local(),
                    service: Some(name("docker-filter")),
                },
                "--json --instance local logs docker-filter --follow --timestamps --tail 1000",
            ),
        ] {
            assert_eq!(line(&request), expected);
            let up = matches!(request, Request::Up { .. } | Request::Start { .. });
            assert_eq!(expected.contains("--no-use"), up, "{expected}");
        }
    }
}
