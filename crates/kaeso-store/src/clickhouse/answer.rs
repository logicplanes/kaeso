use std::fmt;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::SERVER;
use secrecy::ExposeSecret;

use super::ClickHouse;
use crate::StoreError;

const ASK_WAIT: Duration = Duration::from_secs(5);
const BODY_READ: usize = 4096;
const BODY_SHOWN: usize = 120;
const SERVER_SHOWN: usize = 60;

const HELP: &str =
    "https://docs.kaeso.app/self-hosting/troubleshooting#something-else-answers-for-clickhouse";

// ClickHouse's `ACCESS_DENIED`. A wrong password is another code, 516.
const ACCESS_DENIED: &str = "Code: 497.";

const PASSWORD_REFUSED: [&str; 4] = [
    "Code: 516.", // AUTHENTICATION_FAILED
    "Code: 194.", // REQUIRED_PASSWORD
    "Code: 193.", // WRONG_PASSWORD
    "Code: 192.", // UNKNOWN_USER
];
const NOT_ENOUGH_SPACE: &str = "Code: 243.";
// The system's ENOSPC, which ClickHouse passes on under the code of whatever it was doing.
const NO_SPACE_LEFT: &str = "strerror: No space left on device";

pub(crate) fn says_disk_full(message: &str) -> bool {
    in_clickhouses_words(message)
        && (message.starts_with(NOT_ENOUGH_SPACE) || message.contains(NO_SPACE_LEFT))
}

pub(crate) fn says_password_refused(message: &str) -> bool {
    PASSWORD_REFUSED
        .iter()
        .any(|code| message.starts_with(code))
}

// What ClickHouse's own error texts start with, by the kind of exception:
// https://github.com/ClickHouse/ClickHouse/blob/v26.3.79.6-lts/src/Common/Exception.cpp
const CLICKHOUSE_SAYS: [&str; 4] = [
    "Code: ",
    "Poco::Exception. Code: ",
    "std::exception. Code: ",
    "Unknown exception. Code: ",
];
// What ClickHouse's client itself calls a bad response: a 200 without a result in it.
const CLIENT_SAYS: [&str; 2] = [
    "Expected at least one column in the header",
    "Could not read columns header",
];

const PASSWORD_HEADER: &str = "x-clickhouse-key";

// Every right the migrations, the log writer and the retention jobs use.
const RIGHTS: &str =
    "SELECT, INSERT, ALTER, CREATE DATABASE, CREATE TABLE, CREATE VIEW, DROP TABLE, DROP VIEW";

/// What answered at ClickHouse's address when it wasn't ClickHouse: a proxy, a load balancer or a
/// service mesh's sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherAnswer {
    /// Unknown when asking once more got another answer than the one that failed.
    status: Option<StatusCode>,
    server: Option<String>,
    body: Option<String>,
}

impl OtherAnswer {
    pub fn status(&self) -> Option<StatusCode> {
        self.status
    }

    /// Whether it may pass by itself, as while ClickHouse or the proxy's way to it starts.
    pub fn may_pass(&self) -> bool {
        self.status.is_none_or(|status| {
            matches!(
                status,
                StatusCode::BAD_GATEWAY
                    | StatusCode::SERVICE_UNAVAILABLE
                    | StatusCode::GATEWAY_TIMEOUT
            )
        })
    }
}

impl fmt::Display for OtherAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("something between Kaeso and ClickHouse answered in its place")?;
        match (self.status, &self.server) {
            (Some(status), Some(server)) => write!(f, ": {status} from the server `{server}`")?,
            (Some(status), None) => write!(f, ": {status}")?,
            (None, Some(server)) => write!(f, ": the server `{server}`")?,
            (None, None) => {}
        }
        if let Some(body) = &self.body {
            write!(f, ", \"{body}\"")?;
        }
        write!(
            f,
            ". Check that KAESO_CLICKHOUSE_URL is the address of ClickHouse's HTTP interface, and that \
             every proxy and service mesh policy on the way lets Kaeso through: {HELP}"
        )
    }
}

/// A right ClickHouse says Kaeso's user lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingRight {
    user: String,
    right: String,
    grant: String,
}

impl MissingRight {
    fn read(message: &str, user: &str, database: &str) -> Option<MissingRight> {
        if !message.starts_with(ACCESS_DENIED) {
            return None;
        }
        let (_, right) = message.split_once("necessary to have the grant ")?;
        let right = right
            .split_once(". (")
            .map_or(right, |(right, _)| right)
            .trim();
        let user = if user.is_empty() { "default" } else { user };
        let own = right
            .rsplit_once(" ON ")
            .and_then(|(_, on)| on.split_once('.'))
            .is_some_and(|(on, _)| on.trim_matches('`') == database);
        let grant = if own {
            format!("{RIGHTS} ON {}.*", identifier(database))
        } else {
            right.to_owned()
        };
        Some(MissingRight {
            user: user.to_owned(),
            right: right.to_owned(),
            grant,
        })
    }
}

impl fmt::Display for MissingRight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "its user {user} lacks a right Kaeso needs: {}. Run as a ClickHouse admin: GRANT {} TO {user}",
            self.right,
            self.grant,
            user = identifier(&self.user),
        )
    }
}

fn identifier(name: &str) -> String {
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    if plain {
        name.to_owned()
    } else {
        format!("`{}`", name.replace('\\', "\\\\").replace('`', "\\`"))
    }
}

/// What a request without the user and the password got at ClickHouse's address.
struct Probe {
    clickhouse: bool,
    status: StatusCode,
    server: Option<String>,
    body: Option<String>,
}

impl Probe {
    // ClickHouse's client gives an answer without a body as its status, such as `403 Forbidden`.
    fn says(&self, message: &str) -> bool {
        match &self.body {
            Some(body) => first_words(message, BODY_SHOWN).as_ref() == Some(body),
            None => message == self.status.to_string(),
        }
    }
}

impl ClickHouse {
    /// Names who refused, for an error that only carries what was answered: something else at
    /// ClickHouse's address, which it asks once more to see, or ClickHouse for want of a right.
    /// Every other error comes back as it was.
    pub async fn explain(&self, error: StoreError) -> StoreError {
        use clickhouse::error::Error;
        let StoreError::ClickHouse(e) = &error else {
            return error;
        };
        match e {
            Error::Network(_) | Error::TimedOut => error,
            Error::BadResponse(message) if in_clickhouses_words(message) => {
                match MissingRight::read(message, &self.user, &self.database) {
                    Some(right) => StoreError::ClickHouseRight(right),
                    None => error,
                }
            }
            Error::BadResponse(message) if !CLIENT_SAYS.contains(&message.as_str()) => {
                match self.probe().await {
                    Some(probe) if probe.says(message) => {
                        if probe.clickhouse {
                            return error;
                        }
                        StoreError::ClickHouseIntercepted(OtherAnswer {
                            status: Some(probe.status),
                            server: probe.server,
                            body: probe.body,
                        })
                    }
                    probe => StoreError::ClickHouseIntercepted(OtherAnswer {
                        status: None,
                        server: probe.filter(|p| !p.clickhouse).and_then(|p| p.server),
                        body: self.without_password(message),
                    }),
                }
            }
            _ => match self.probe().await {
                Some(probe) if !probe.clickhouse && probe.status.is_success() => {
                    StoreError::ClickHouseIntercepted(OtherAnswer {
                        status: Some(probe.status),
                        server: probe.server,
                        body: probe.body,
                    })
                }
                _ => error,
            },
        }
    }

    // Asks without the user and the password: ClickHouse names itself in the headers of a refusal
    // too, and a page that shows the request it got has no password to show in the log.
    async fn probe(&self) -> Option<Probe> {
        let mut response = self
            .asking()?
            .post(self.address.clone())
            .body("SELECT 1")
            .send()
            .await
            .ok()?;
        let headers = response.headers();
        let named = headers
            .keys()
            .any(|name| name.as_str().starts_with("x-clickhouse-"));
        let server = headers
            .get(SERVER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| first_words(v, SERVER_SHOWN));
        let status = response.status();
        let mut body = Vec::new();
        while body.len() < BODY_READ
            && let Ok(Some(chunk)) = response.chunk().await
        {
            body.extend_from_slice(&chunk);
        }
        body.truncate(BODY_READ);
        let body = String::from_utf8_lossy(&body);
        Some(Probe {
            // By its own words, too: a proxy in front of it may take its headers off.
            clickhouse: named || in_clickhouses_words(&body) || body.trim() == "1",
            status,
            server,
            body: first_words(&body, BODY_SHOWN),
        })
    }

    // Like ClickHouse's client, past any proxy the environment names and without following a
    // redirect.
    fn asking(&self) -> Option<&reqwest::Client> {
        self.asking
            .get_or_init(|| {
                reqwest::Client::builder()
                    .no_proxy()
                    .redirect(reqwest::redirect::Policy::none())
                    .pool_max_idle_per_host(0)
                    .timeout(ASK_WAIT)
                    .build()
                    .ok()
            })
            .as_ref()
    }

    // The answer to a request that carried the password, which a page may show as it came or
    // escaped, beside the header it came in.
    fn without_password(&self, message: &str) -> Option<String> {
        let shown = self.password.as_ref().is_some_and(|password| {
            let password = password.expose_secret();
            !password.is_empty() && message.contains(password)
        });
        if shown || message.to_ascii_lowercase().contains(PASSWORD_HEADER) {
            return None;
        }
        first_words(message, BODY_SHOWN)
    }
}

fn in_clickhouses_words(text: &str) -> bool {
    CLICKHOUSE_SAYS.iter().any(|start| text.starts_with(start))
}

fn first_words(text: &str, most: usize) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.starts_with('<') {
        return None;
    }
    let line: String = line.chars().filter(|c| !c.is_control()).collect();
    let mut words: String = line.chars().take(most).collect();
    if words.len() < line.len() {
        words.push('…');
    }
    Some(words)
}
