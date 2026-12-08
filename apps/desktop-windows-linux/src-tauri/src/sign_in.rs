use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;
use uuid::Uuid;

pub const SCHEME: &str = "kaeso";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    pub fn new(verifier: String) -> Self {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        Self {
            verifier,
            challenge,
        }
    }
}

fn is_base64url(text: &str, length: std::ops::RangeInclusive<usize>) -> bool {
    length.contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// What the browser hands back: `kaeso://sign-in?code=…&state=…` and nothing else.
#[derive(Debug, PartialEq, Eq)]
pub struct Callback {
    pub code: String,
    pub state: String,
}

impl Callback {
    pub fn read(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://")?;
        let (host, query) = rest.split_once('?')?;
        if !scheme.eq_ignore_ascii_case(SCHEME)
            || !host.trim_end_matches('/').eq_ignore_ascii_case("sign-in")
            || host.matches('/').count() > 1
            || query.contains('#')
        {
            return None;
        }
        let (mut code, mut state) = (None, None);
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=')?;
            let slot = match name {
                "code" => &mut code,
                "state" => &mut state,
                _ => return None,
            };
            if slot.replace(value).is_some() {
                return None;
            }
        }
        let (code, state) = (code?, state?);
        (is_base64url(code, 43..=512) && is_base64url(state, 16..=128)).then(|| Self {
            code: code.to_owned(),
            state: state.to_owned(),
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A sign-in loads the console's callback page, which exchanges the code.
    Page(Url),
    /// A recent sign-in hands the code to the dialog that asked, so the person keeps the page and the action they were in.
    Handoff { code: String, verifier: String },
}

#[derive(Debug, Clone)]
pub struct Attempt {
    pub instance: Uuid,
    pub origin: Url,
    pub pkce: Pkce,
    pub state: String,
    pub recent: bool,
}

impl Attempt {
    /// RFC 7636 section 4.1: 32 random octets, which base64url turns into a 43-character verifier.
    pub fn begin(instance: Uuid, origin: Url, recent: bool) -> Option<Self> {
        let (mut verifier, mut state) = ([0u8; 32], [0u8; 16]);
        getrandom::fill(&mut verifier).ok()?;
        getrandom::fill(&mut state).ok()?;
        Some(Self {
            instance,
            origin,
            pkce: Pkce::new(URL_SAFE_NO_PAD.encode(verifier)),
            state: URL_SAFE_NO_PAD.encode(state),
            recent,
        })
    }

    pub fn start_url(&self) -> Url {
        self.page(
            "/sign-in/app",
            &format!(
                "challenge={}&state={}{}",
                self.pkce.challenge,
                self.state,
                if self.recent { "&recent=1" } else { "" }
            ),
        )
    }

    pub fn outcome(&self, callback: &str) -> Option<Outcome> {
        let reply = Callback::read(callback)?;
        // The state is what stops a forged callback; a comparison that stops at the first difference would leak it byte by byte.
        if !bool::from(reply.state.as_bytes().ct_eq(self.state.as_bytes())) {
            return None;
        }
        Some(if self.recent {
            Outcome::Handoff {
                code: reply.code,
                verifier: self.pkce.verifier.clone(),
            }
        } else {
            // The code and the verifier travel in the fragment, which never reaches a server or its access log.
            Outcome::Page(self.page(
                "/sign-in/app-callback",
                &format!("code={}&verifier={}", reply.code, self.pkce.verifier),
            ))
        })
    }

    fn page(&self, path: &str, fragment: &str) -> Url {
        let mut url = self.origin.clone();
        url.set_path(path);
        url.set_query(None);
        url.set_fragment(Some(fragment));
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "c0de_c0de-c0de_c0de-c0de_c0de-c0de_c0de-c0d";
    const STATE: &str = "state_state-state_st";

    fn attempt(recent: bool) -> Attempt {
        Attempt {
            instance: Uuid::nil(),
            origin: Url::parse("https://kaeso.example.com/").unwrap(),
            pkce: Pkce::new("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_owned()),
            state: STATE.to_owned(),
            recent,
        }
    }

    #[test]
    fn the_challenge_is_the_verifiers_sha_256_as_rfc_7636_shows_it() {
        assert_eq!(
            attempt(false).pkce.challenge,
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_new_attempt_has_a_43_character_verifier_and_its_own_state() {
        let origin = Url::parse("https://kaeso.example.com/").unwrap();
        let (a, b) = (
            Attempt::begin(Uuid::nil(), origin.clone(), false).unwrap(),
            Attempt::begin(Uuid::nil(), origin, false).unwrap(),
        );
        assert_eq!(a.pkce.verifier.len(), 43);
        assert_eq!(a.pkce.challenge.len(), 43);
        assert_eq!(a.state.len(), 22);
        assert_ne!(a.pkce.verifier, b.pkce.verifier);
        assert_ne!(a.state, b.state);
    }

    #[test]
    fn the_browser_opens_the_instances_app_sign_in_page_with_the_challenge_in_the_fragment() {
        assert_eq!(
            attempt(false).start_url().as_str(),
            format!(
                "https://kaeso.example.com/sign-in/app#challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&state={STATE}"
            )
        );
        assert!(
            attempt(true)
                .start_url()
                .as_str()
                .ends_with(&format!("&state={STATE}&recent=1"))
        );
    }

    #[test]
    fn a_sign_in_that_comes_back_loads_the_callback_page_with_code_and_verifier() {
        let outcome = attempt(false).outcome(&format!("kaeso://sign-in?code={CODE}&state={STATE}"));
        let page = format!(
            "https://kaeso.example.com/sign-in/app-callback#code={CODE}&verifier=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
        );
        assert_eq!(outcome, Some(Outcome::Page(Url::parse(&page).unwrap())));
    }

    #[test]
    fn a_recent_sign_in_hands_the_code_to_the_page_instead_of_loading_one() {
        let outcome = attempt(true).outcome(&format!("KAESO://sign-in/?state={STATE}&code={CODE}"));
        assert_eq!(
            outcome,
            Some(Outcome::Handoff {
                code: CODE.to_owned(),
                verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_owned()
            })
        );
    }

    #[test]
    fn a_callback_with_another_state_or_shape_is_refused() {
        let attempt = attempt(false);
        for callback in [
            format!("kaeso://sign-in?code={CODE}&state=another_state-another"),
            format!("kaeso://sign-in?code={CODE}"),
            format!("kaeso://sign-in?code={CODE}&state={STATE}&next=/settings"),
            format!("kaeso://sign-in?code={CODE}&code={CODE}&state={STATE}"),
            format!("kaeso://sign-in?code=short&state={STATE}"),
            format!("kaeso://sign-in?code={CODE}&state={STATE}#fragment"),
            format!("kaeso://sign-in/extra/path?code={CODE}&state={STATE}"),
            format!("kaeso://owner@sign-in?code={CODE}&state={STATE}"),
            format!("kaeso://open?code={CODE}&state={STATE}"),
            format!("https://sign-in?code={CODE}&state={STATE}"),
            format!("kaeso://sign-in?code={CODE}%2B&state={STATE}"),
            "kaeso://sign-in".to_owned(),
        ] {
            assert_eq!(attempt.outcome(&callback), None, "{callback}");
        }
    }
}
