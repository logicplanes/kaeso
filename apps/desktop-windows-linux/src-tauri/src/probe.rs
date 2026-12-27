use std::error::Error as _;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Problem {
    NotKaeso,
    HostNotFound,
    Unreachable,
    TimedOut,
    Gateway { status: u16 },
    Certificate,
}

impl Problem {
    pub fn retries(self) -> bool {
        matches!(
            self,
            Self::HostNotFound | Self::Unreachable | Self::TimedOut | Self::Gateway { .. }
        )
    }

    // A server answered, so its page is shown: an install behind a proxy that asks for a sign-in first answers like this.
    pub fn has_page(self) -> bool {
        self == Self::NotKaeso
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Methods {
    pub app_handoff: bool,
    // Whether somebody has created the first account.
    pub set_up: bool,
}

#[derive(Deserialize)]
struct Answer {
    #[serde(rename = "password")]
    _password: bool,
    #[serde(rename = "magic_link")]
    _magic_link: bool,
    // Installs from before the handoff don't send the field; they sign in inside the app as they always did.
    #[serde(default)]
    app_handoff: bool,
    #[serde(default = "yes")]
    set_up: bool,
}

const fn yes() -> bool {
    true
}

pub fn endpoint(origin: &Url) -> Url {
    let mut url = origin.clone();
    url.set_path("/platform/v1/auth/methods");
    url
}

pub fn read(status: u16, body: &[u8]) -> Result<Methods, Problem> {
    if (502..=504).contains(&status) {
        return Err(Problem::Gateway { status });
    }
    if status != 200 {
        return Err(Problem::NotKaeso);
    }
    serde_json::from_slice::<Answer>(body)
        .map(|answer| Methods {
            app_handoff: answer.app_handoff,
            set_up: answer.set_up,
        })
        .map_err(|_| Problem::NotKaeso)
}

fn classify(error: &reqwest::Error) -> Problem {
    if error.is_timeout() {
        return Problem::TimedOut;
    }
    let mut chain = String::new();
    let mut source = error.source();
    while let Some(cause) = source {
        chain.push_str(&cause.to_string().to_lowercase());
        chain.push('\n');
        source = cause.source();
    }
    reason(&chain)
}

pub fn reason(chain: &str) -> Problem {
    if chain.contains("certificate") || chain.contains("tls") || chain.contains("handshake") {
        Problem::Certificate
    } else if chain.contains("dns")
        || chain.contains("lookup")
        || chain.contains("resolve")
        || chain.contains("name or service not known")
    {
        Problem::HostNotFound
    } else {
        Problem::Unreachable
    }
}

// The methods are public: the request carries no cookie, so nothing of the web view's session leaves with it.
pub async fn check(origin: &Url) -> Result<Methods, Problem> {
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| Problem::Unreachable)?;
    let response = client
        .get(endpoint(origin))
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|error| classify(&error))?;
    let status = response.status().as_u16();
    let body = response.bytes().await.map_err(|error| classify(&error))?;
    read(status, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_the_installs_public_sign_in_methods() {
        let origin = Url::parse("https://kaeso.example.com/").unwrap();
        assert_eq!(
            endpoint(&origin).as_str(),
            "https://kaeso.example.com/platform/v1/auth/methods"
        );
    }

    #[test]
    fn an_install_answers_with_its_methods() {
        assert_eq!(
            read(
                200,
                br#"{"password":true,"magic_link":false,"app_handoff":true}"#
            ),
            Ok(Methods {
                app_handoff: true,
                set_up: true
            })
        );
        assert_eq!(
            read(200, br#"{"password":true,"magic_link":false}"#),
            Ok(Methods {
                app_handoff: false,
                set_up: true
            })
        );
        assert!(
            !read(
                200,
                br#"{"password":true,"magic_link":false,"set_up":false}"#
            )
            .unwrap()
            .set_up
        );
    }

    #[test]
    fn another_site_is_not_kaeso() {
        assert_eq!(read(200, b"<html>"), Err(Problem::NotKaeso));
        assert_eq!(read(200, br#"{"ok":true}"#), Err(Problem::NotKaeso));
        assert_eq!(read(404, b""), Err(Problem::NotKaeso));
    }

    #[test]
    fn a_proxy_without_its_install_is_a_gateway_problem_that_retries() {
        assert_eq!(read(502, b""), Err(Problem::Gateway { status: 502 }));
        assert!(Problem::Gateway { status: 503 }.retries());
        assert!(!Problem::NotKaeso.retries());
        assert!(!Problem::Certificate.retries());
    }

    #[test]
    fn only_a_server_that_answers_has_a_page_to_show() {
        assert!(Problem::NotKaeso.has_page());
        for problem in [
            Problem::HostNotFound,
            Problem::Unreachable,
            Problem::TimedOut,
            Problem::Gateway { status: 502 },
            Problem::Certificate,
        ] {
            assert!(!problem.has_page());
        }
    }

    #[test]
    fn a_failed_request_is_told_apart_by_its_cause() {
        assert_eq!(
            reason("invalid peer certificate: unknownissuer"),
            Problem::Certificate
        );
        assert_eq!(
            reason("dns error: failed to lookup address information"),
            Problem::HostNotFound
        );
        assert_eq!(
            reason("tcp connect error: connection refused"),
            Problem::Unreachable
        );
    }

    #[test]
    fn a_problem_reaches_the_page_by_its_kind() {
        assert_eq!(
            serde_json::to_string(&Problem::Gateway { status: 502 }).unwrap(),
            r#"{"kind":"gateway","status":502}"#
        );
        assert_eq!(
            serde_json::to_string(&Problem::HostNotFound).unwrap(),
            r#"{"kind":"host-not-found"}"#
        );
    }
}
