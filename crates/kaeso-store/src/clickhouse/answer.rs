use std::fmt;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::SERVER;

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

// Every right the migrations, the log writer and the retention jobs use
// (`a_user_with_only_the_rights_named_migrates_writes_and_deletes`).
const RIGHTS: &str =
    "SELECT, INSERT, ALTER, CREATE DATABASE, CREATE TABLE, CREATE VIEW, DROP TABLE, DROP VIEW";

/// What answered at ClickHouse's address when it wasn't ClickHouse: a proxy, a load balancer or a
/// service mesh's sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherAnswer {
    status: StatusCode,
    server: Option<String>,
    body: Option<String>,
}

impl OtherAnswer {
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// Whether it says that it doesn't reach ClickHouse, as while ClickHouse starts.
    pub fn nothing_behind_it(&self) -> bool {
        matches!(
            self.status,
            StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE | StatusCode::GATEWAY_TIMEOUT
        )
    }
}

impl fmt::Display for OtherAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "something between Kaeso and ClickHouse answered in its place: {}",
            self.status
        )?;
        if let Some(server) = &self.server {
            write!(f, " from the server `{server}`")?;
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
            Error::BadResponse(message) if message.starts_with("Code: ") => {
                match MissingRight::read(message, &self.user, &self.database) {
                    Some(right) => StoreError::ClickHouseRight(right),
                    None => error,
                }
            }
            _ => match self.answered_by_another().await {
                Some(answer)
                    if matches!(e, Error::BadResponse(_)) || answer.status.is_success() =>
                {
                    StoreError::ClickHouseIntercepted(answer)
                }
                _ => error,
            },
        }
    }

    // Asks without the user and the password: ClickHouse names itself in the headers of a refusal
    // too, and a page that shows the request it got has no password to show in the log.
    async fn answered_by_another(&self) -> Option<OtherAnswer> {
        // Like ClickHouse's client, past any proxy the environment names and without following a
        // redirect.
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(ASK_WAIT)
            .build()
            .ok()?;
        let mut response = http
            .post(self.address.clone())
            .body("SELECT 1")
            .send()
            .await
            .ok()?;
        let headers = response.headers();
        if headers
            .keys()
            .any(|name| name.as_str().starts_with("x-clickhouse-"))
        {
            return None;
        }
        let server = headers
            .get(SERVER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| shown(v, SERVER_SHOWN));
        let status = response.status();
        let mut body = Vec::new();
        while body.len() < BODY_READ
            && let Ok(Some(chunk)) = response.chunk().await
        {
            body.extend_from_slice(&chunk);
        }
        body.truncate(BODY_READ);
        let body = String::from_utf8_lossy(&body);
        // ClickHouse's own words, from behind a proxy that takes its headers off.
        if body.starts_with("Code: ") || body.trim() == "1" {
            return None;
        }
        Some(OtherAnswer {
            status,
            server,
            body: shown(&body, BODY_SHOWN),
        })
    }
}

fn shown(text: &str, most: usize) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.starts_with('<') {
        return None;
    }
    let mut shown: String = line
        .chars()
        .filter(|c| !c.is_control())
        .take(most)
        .collect();
    if shown.len() < line.len() {
        shown.push('…');
    }
    Some(shown)
}
