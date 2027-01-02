use std::time::Duration;

use kaeso_core::providers::has_scheme;
use kaeso_upstream::guard::{self, Lookup, Reach};
use url::{Host, Url};

use crate::config::InstalledWith;
use crate::platform::error::ApiError;
use crate::services::custom_providers::Reachability;

// What Docker calls the computer its containers run on.
const COMPUTER: &str = "host.docker.internal";
const COMMAND: &str = "kaeso local servers on";
const LOOKED_UP_WITHIN: Duration = Duration::from_secs(2);

pub(super) struct Opens {
    pub setting: &'static str,
    // Whether the command for an install on somebody's own computer opens it too.
    pub by_command: bool,
}

pub(super) const CUSTOM_PROVIDERS: Opens = Opens {
    setting: "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
    by_command: true,
};
pub(super) const MCP_SERVERS: Opens = Opens {
    setting: "KAESO_MCP_SERVERS_ALLOWED_NETWORKS",
    by_command: true,
};
pub(super) const GUARDRAILS: Opens = Opens {
    setting: "KAESO_GUARDRAILS_ALLOWED_NETWORKS",
    by_command: false,
};
pub(super) const WEBHOOKS: Opens = Opens {
    setting: "KAESO_WEBHOOKS_ALLOWED_NETWORKS",
    by_command: false,
};

pub(super) struct Given<'a> {
    pub param: &'static str,
    pub typed: &'a str,
    pub url: &'a Url,
}

fn is_computer(url: &Url) -> bool {
    url.host() == Some(Host::Domain(COMPUTER))
}

fn is_kaeso_itself(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback() || ip.is_unspecified(),
        Some(Host::Ipv6(ip)) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|ip| ip.is_loopback() || ip.is_unspecified())
        }
        None => false,
    }
}

// A path or query can hold a key, so an address with one is answered with the host alone.
fn instead(given: &Given<'_>) -> String {
    let url = given.url;
    if url.path() != "/" || url.query().is_some() {
        return COMPUTER.to_owned();
    }
    let port = url
        .port()
        .map_or_else(String::new, |port| format!(":{port}"));
    if has_scheme(given.typed) {
        format!("{}://{COMPUTER}{port}", url.scheme())
    } else {
        format!("{COMPUTER}{port}")
    }
}

/// What works instead of an address that names Kaeso's own container or the computer it runs on.
/// It is told from the address as typed, the install's settings and where Docker's own name for
/// that computer leads; nothing is connected to.
pub(super) async fn refusal(
    installed: InstalledWith,
    opens: &Opens,
    given: &Given<'_>,
    found: Reachability,
    reach: &Reach,
    lookup: &Lookup,
) -> Option<ApiError> {
    let setting = opens.setting;
    let by_command = opens.by_command && installed == InstalledWith::Local;
    let invalid = |message: String| Some(ApiError::invalid(given.param, message));
    if is_computer(given.url) {
        return match found {
            Reachability::Refused | Reachability::Unknown if by_command => invalid(format!(
                "Let Kaeso reach this computer's servers with `{COMMAND}`, then try again."
            )),
            Reachability::Refused => invalid(format!(
                "`{COMPUTER}` isn't allowed; whoever runs Kaeso can allow it in `{setting}`."
            )),
            Reachability::Allowed | Reachability::Unknown => None,
        };
    }
    if found != Reachability::Refused || !is_kaeso_itself(given.url) {
        return None;
    }
    let port = given.url.port_or_known_default().unwrap_or_default();
    let private = reach.without_public();
    let computer = guard::resolve(COMPUTER, port, &private, lookup);
    let typed = given.url.host_str().unwrap_or_default();
    let address = instead(given);
    if matches!(
        tokio::time::timeout(LOOKED_UP_WITHIN, computer).await,
        Ok(Ok(_))
    ) {
        return Some(ApiError::OtherHost {
            param: given.param,
            message: format!("`{typed}` is Kaeso's own container; enter `{address}` instead."),
            host: COMPUTER,
        });
    }
    invalid(if by_command {
        format!("Let Kaeso reach this computer's servers with `{COMMAND}`, then enter `{address}`.")
    } else {
        format!("`{typed}` is Kaeso itself; enter an address that is public or in `{setting}`.")
    })
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, SocketAddr};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const ALLOWED: &str = "192.168.5.2/32";

    fn leads_to(ip: Option<&'static str>) -> (Lookup, Arc<AtomicUsize>) {
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = asked.clone();
        let lookup = Lookup::new(move |host, port| {
            counted.fetch_add(1, Ordering::SeqCst);
            assert_eq!(host, COMPUTER, "only Docker's own name is looked up");
            Box::pin(async move {
                let ip: IpAddr = ip
                    .and_then(|ip| ip.parse().ok())
                    .ok_or(std::io::ErrorKind::NotFound)?;
                Ok(vec![SocketAddr::new(ip, port)])
            })
        });
        (lookup, asked)
    }

    struct Case {
        installed: InstalledWith,
        opens: Opens,
        allowed: Option<&'static str>,
        ip: Option<&'static str>,
        found: Reachability,
    }

    async fn said(case: &Case, typed: &str) -> Option<(String, Option<&'static str>)> {
        let url = kaeso_core::providers::base_url(typed).unwrap();
        let networks = case.allowed.map(|n| n.parse().unwrap());
        let (lookup, _) = leads_to(case.ip);
        let given = Given {
            param: "base_url",
            typed,
            url: &url,
        };
        let reach = Reach::networks(networks.into_iter().collect());
        let refused = refusal(
            case.installed,
            &case.opens,
            &given,
            case.found,
            &reach,
            &lookup,
        )
        .await?;
        Some(match refused {
            ApiError::InvalidRequest { message, param } => {
                assert_eq!(param.as_deref(), Some("base_url"));
                (message, None)
            }
            ApiError::OtherHost {
                message,
                param,
                host,
            } => {
                assert_eq!(param, "base_url");
                (message, Some(host))
            }
            other => panic!("{other:?}"),
        })
    }

    fn open() -> Case {
        Case {
            installed: InstalledWith::Local,
            opens: CUSTOM_PROVIDERS,
            allowed: Some(ALLOWED),
            ip: Some("192.168.5.2"),
            found: Reachability::Refused,
        }
    }

    fn closed() -> Case {
        Case {
            allowed: None,
            ..open()
        }
    }

    #[tokio::test]
    async fn every_way_to_write_kaesos_own_address_is_answered_with_the_one_that_works() {
        for (typed, named, address) in [
            (
                "http://127.0.0.1:1234",
                "127.0.0.1",
                "http://host.docker.internal:1234",
            ),
            (
                "http://localhost:11434/v1",
                "localhost",
                "http://host.docker.internal:11434",
            ),
            (
                "http://[::1]:1234",
                "[::1]",
                "http://host.docker.internal:1234",
            ),
            (
                "http://0.0.0.0:1234",
                "0.0.0.0",
                "http://host.docker.internal:1234",
            ),
            (
                "http://[::ffff:127.0.0.1]:1234",
                "[::ffff:7f00:1]",
                "http://host.docker.internal:1234",
            ),
            ("localhost:1234", "localhost", "host.docker.internal:1234"),
            (
                "https://localhost",
                "localhost",
                "https://host.docker.internal",
            ),
            (
                "http://localhost:12434/engines",
                "localhost",
                "host.docker.internal",
            ),
        ] {
            assert_eq!(
                said(&open(), typed).await,
                Some((
                    format!("`{named}` is Kaeso's own container; enter `{address}` instead."),
                    Some(COMPUTER)
                )),
                "{typed}"
            );
        }
    }

    #[tokio::test]
    async fn on_somebodys_own_computer_the_command_that_allows_its_servers_comes_first() {
        let then = "Let Kaeso reach this computer's servers with `kaeso local servers on`, then enter `http://host.docker.internal:1234`.";
        let again = "Let Kaeso reach this computer's servers with `kaeso local servers on`, then try again.";
        let unknown = Case {
            ip: None,
            ..closed()
        };
        for case in [closed(), unknown] {
            assert_eq!(
                said(&case, "http://127.0.0.1:1234").await,
                Some((then.to_owned(), None))
            );
        }
        for found in [Reachability::Refused, Reachability::Unknown] {
            let case = Case { found, ..closed() };
            assert_eq!(
                said(&case, "http://host.docker.internal:1234").await,
                Some((again.to_owned(), None))
            );
        }
    }

    #[tokio::test]
    async fn on_a_server_no_address_is_named_that_kaeso_may_not_reach() {
        let own = "`localhost` is Kaeso itself; enter an address that is public or in `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`.";
        let computer = "`host.docker.internal` isn't allowed; whoever runs Kaeso can allow it in `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`.";
        for installed in [InstalledWith::Compose, InstalledWith::Helm] {
            let case = Case {
                installed,
                ..closed()
            };
            assert_eq!(
                said(&case, "http://localhost:1234").await,
                Some((own.to_owned(), None))
            );
            assert_eq!(
                said(&case, "http://host.docker.internal:1234").await,
                Some((computer.to_owned(), None))
            );
            let opened = Case {
                installed,
                ..open()
            };
            assert_eq!(
                said(&opened, "http://localhost:1234").await.unwrap().1,
                Some(COMPUTER)
            );
        }
    }

    #[tokio::test]
    async fn the_command_is_named_only_for_what_it_opens() {
        let case = Case {
            opens: WEBHOOKS,
            ..closed()
        };
        assert_eq!(
            said(&case, "http://localhost:1234").await.unwrap().0,
            "`localhost` is Kaeso itself; enter an address that is public or in `KAESO_WEBHOOKS_ALLOWED_NETWORKS`."
        );
        assert_eq!(
            said(&case, "http://host.docker.internal:1234")
                .await
                .unwrap()
                .0,
            "`host.docker.internal` isn't allowed; whoever runs Kaeso can allow it in `KAESO_WEBHOOKS_ALLOWED_NETWORKS`."
        );
    }

    #[tokio::test]
    async fn dockers_name_counts_only_while_it_leads_to_an_allowed_private_address() {
        for ip in ["1.1.1.1", "169.254.169.254", "192.168.5.3"] {
            let case = Case {
                ip: Some(ip),
                ..open()
            };
            let (message, host) = said(&case, "https://localhost:1234").await.unwrap();
            assert_eq!(host, None, "{ip}: {message}");
        }
    }

    #[tokio::test]
    async fn another_address_is_neither_explained_nor_looked_up() {
        for typed in [
            "http://10.0.0.8:1234",
            "http://169.254.169.254",
            "http://nas.example.com:1234",
        ] {
            let url = Url::parse(typed).unwrap();
            let (lookup, asked) = leads_to(Some("192.168.5.2"));
            let given = Given {
                param: "url",
                typed,
                url: &url,
            };
            let reach = Reach::public_only();
            let refused = refusal(
                InstalledWith::Local,
                &MCP_SERVERS,
                &given,
                Reachability::Refused,
                &reach,
                &lookup,
            )
            .await;
            assert!(refused.is_none(), "{typed}");
            assert_eq!(asked.load(Ordering::SeqCst), 0, "{typed}");
        }
    }

    #[tokio::test]
    async fn a_path_or_query_never_comes_back_in_the_answer() {
        let typed = "http://localhost:3000/mcp?key=s3cret";
        let url = Url::parse(typed).unwrap();
        let (lookup, _) = leads_to(Some("192.168.5.2"));
        let given = Given {
            param: "url",
            typed,
            url: &url,
        };
        let reach = Reach::networks(vec![ALLOWED.parse().unwrap()]);
        let refused = refusal(
            InstalledWith::Local,
            &MCP_SERVERS,
            &given,
            Reachability::Refused,
            &reach,
            &lookup,
        )
        .await
        .unwrap();
        assert_eq!(
            refused.to_string(),
            "`localhost` is Kaeso's own container; enter `host.docker.internal` instead."
        );
    }
}
