//! What keeps a conversation on the prompt cache of a ChatGPT account.
//!
//! OpenAI keeps cached input on single machines. For an API key it finds the right one by the
//! request itself and its `prompt_cache_key`; on the route of a ChatGPT plan by two headers only,
//! as Codex sends them: `session-id`, the same for all of a conversation (openai/codex#44862), and
//! `x-codex-turn-state`, which a reply hands out and the later requests of that turn return.
//!
//! Both belong to one person's requests on one provider key. OpenAI gets a value derived from the
//! session id, so equal ids of two people never meet and an app's own id stays with Kaeso. The app
//! gets the turn state sealed, and only the provider key it came from ever sees it again. An answer
//! that names either is cleared of it where it comes in.
//!
//! A person is who a Kaeso key belongs to, be it a member or a service account. An app that serves
//! many people with one key is one person here, and equal ids of its people are one conversation.

use axum::http::HeaderMap;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use kaeso_codecs::HeaderList;
use kaeso_codecs::openai_responses::AnswerFilter;
use kaeso_crypto::{ExposeSecret, KeyRing, MacKey, Sealed};
use kaeso_kpp::Request;
use kaeso_store::pg::credentials::KeyInUse;
use kaeso_upstream::{ResponseBody, UpstreamResponse};
use uuid::Uuid;

use super::client_session::{self, ClientSession};
use super::hooks::Caller;

const SESSION: &str = "session-id";
pub(super) const TURN_STATE: &str = "x-codex-turn-state";

// A proxy before Kaeso may take only 4 KiB for all headers of a reply, as nginx does by default, and
// answers 502 for more. A state that would be longer sealed, from about 1.4 KiB on, is left out: the
// session alone still finds the cache.
const MAX_SEALED: usize = 2048;

const PURPOSE: &str = "provider-session";

/// One person's requests on one provider key. A renewed access token keeps the key's revision; a
/// key that is replaced, perhaps by another account, has a new one.
#[derive(Clone, Copy)]
pub(super) struct Affinity {
    person: Uuid,
    project: Uuid,
    key: KeyInUse,
}

impl Affinity {
    /// `None` for a request of nobody in particular, whose sessions could be anyone's.
    pub(super) fn of(member: Option<Uuid>, caller: &Caller, key: KeyInUse) -> Option<Affinity> {
        Some(Affinity {
            person: member.or(caller.user_id).or(caller.service_account_id)?,
            project: caller.project_id,
            key,
        })
    }

    // Codex chooses its header's value by its own rule: a fork of a conversation sends its
    // parent's, a subagent the one of its session. Equal ids stay equal here.
    fn session(
        &self,
        ring: &KeyRing,
        app: &HeaderMap,
        client: Option<&ClientSession>,
        req: &Request,
    ) -> Option<String> {
        let named = client_session::codex_session(app)
            .or_else(|| cache_key(req))
            .or_else(|| client.map(|c| c.session.clone()))?;
        let tag = MacKey::derive(ring, PURPOSE).tag(&[&self.bound_to(), named.as_bytes()]);
        let id = tag.first_chunk::<16>()?;
        Some(
            uuid::Builder::from_custom_bytes(*id)
                .into_uuid()
                .to_string(),
        )
    }

    /// The turn state of a provider's reply as the app gets it.
    pub(super) fn sealed_state(&self, ring: &KeyRing, reply: &HeaderList) -> Option<String> {
        let state = reply.get(TURN_STATE).filter(|s| !s.is_empty())?;
        let sealed = kaeso_crypto::seal(ring, state.as_bytes(), &self.state_aad()).ok()?;
        let sealed = written(&sealed);
        if sealed.len() > MAX_SEALED {
            tracing::debug!(
                bytes = state.len(),
                "a turn state is too long for a reply's headers"
            );
            return None;
        }
        Some(sealed)
    }

    // What doesn't open was made up, or belongs to another key: the request goes without it, as
    // the first one of a turn does.
    fn open(&self, ring: &KeyRing, presented: &str) -> Option<String> {
        if presented.len() > MAX_SEALED {
            return None;
        }
        let mut parts = presented
            .split('.')
            .map(|part| URL_SAFE_NO_PAD.decode(part).ok());
        let mut part = || parts.next().flatten();
        let sealed = Sealed {
            key_id: String::from_utf8(part()?).ok()?,
            nonce: part()?,
            wrapped_key: part()?,
            ciphertext: part()?,
        };
        let state = kaeso_crypto::open(ring, &sealed, &self.state_aad()).ok()?;
        String::from_utf8(state.expose_secret().clone()).ok()
    }

    fn state_aad(&self) -> Vec<u8> {
        [b"turn-state:".as_slice(), &self.bound_to()].concat()
    }

    fn bound_to(&self) -> Vec<u8> {
        [
            self.person.as_bytes().as_slice(),
            self.project.as_bytes(),
            self.key.id.as_bytes(),
            &self.key.revision.to_be_bytes(),
        ]
        .concat()
    }
}

/// Names the conversation in a request to a ChatGPT account, and gives what keeps names out of the
/// answer. A request of nobody in particular names none, and its answer is cleared all the same.
pub(super) fn add_headers(
    affinity: Option<&Affinity>,
    ring: &KeyRing,
    app: &HeaderMap,
    client: Option<&ClientSession>,
    req: &Request,
    to: &mut HeaderList,
) -> Box<AnswerFilter> {
    let mut answer = Box::new(AnswerFilter::new(cache_key(req).as_deref()));
    let Some(affinity) = affinity else {
        return answer;
    };
    let session = affinity.session(ring, app, client, req);
    let state = app
        .get(TURN_STATE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| affinity.open(ring, v));
    for (name, value) in [(SESSION, session), (TURN_STATE, state)] {
        if let Some(value) = value {
            answer.also(&value);
            to.push(name, value);
        }
    }
    answer
}

/// Takes what names the conversation out of an account's answer, before anything reads it.
pub(super) fn clear(mut answer: Box<AnswerFilter>, resp: &mut UpstreamResponse) {
    if let Some(state) = resp.headers.get(TURN_STATE) {
        answer.also(state);
    }
    let body = std::mem::replace(&mut resp.body, ResponseBody::Full(Bytes::new()));
    resp.body = match body {
        ResponseBody::Full(bytes) => ResponseBody::Full(
            [answer.pass(Some(bytes)), answer.pass(None)]
                .concat()
                .into(),
        ),
        ResponseBody::Stream(chunks) => {
            ResponseBody::Stream(chunks.changed(Box::new(move |bytes| answer.pass(bytes))))
        }
    };
}

fn written(sealed: &Sealed) -> String {
    [
        sealed.key_id.as_bytes(),
        &sealed.nonce,
        &sealed.wrapped_key,
        &sealed.ciphertext,
    ]
    .map(|part| URL_SAFE_NO_PAD.encode(part))
    .join(".")
}

fn cache_key(req: &Request) -> Option<String> {
    match req {
        Request::Generate(g) => kaeso_codecs::openai_responses::prompt_cache_key(g),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;
    use kaeso_kpp::{DialectId, RequestKind};
    use serde_json::{Value, json};

    use super::*;

    fn ring() -> KeyRing {
        KeyRing::parse(&kaeso_crypto::generate_master_key()).unwrap()
    }

    fn affinity(person: u128, project: u128, key: u128, revision: i64) -> Affinity {
        Affinity {
            person: Uuid::from_u128(person),
            project: Uuid::from_u128(project),
            key: KeyInUse {
                id: Uuid::from_u128(key),
                revision,
            },
        }
    }

    fn asked(dialect: DialectId, body: &Value) -> Request {
        let body = serde_json::to_vec(body).unwrap();
        kaeso_codecs::dispatch::decode_request(
            dialect,
            RequestKind::Generate,
            &body,
            &HeaderList::new(),
        )
        .unwrap()
    }

    fn codex(session: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(
            "user-agent",
            HeaderValue::from_static("codex-tui/0.180.0 (Debian 13.0.0; x86_64)"),
        );
        h.insert(SESSION, HeaderValue::from_str(session).unwrap());
        h
    }

    #[test]
    fn a_conversation_keeps_one_session_and_two_people_with_one_id_have_two() {
        let ring = ring();
        let hi = asked(
            DialectId::OpenAiResponses,
            &json!({ "model": "m", "input": "Hi", "prompt_cache_key": "thread-1" }),
        );
        let ada = affinity(1, 1, 1, 1);
        let of = |a: Affinity, session: &str| a.session(&ring, &codex(session), None, &hi).unwrap();
        let first = of(ada, "session-1");
        assert_eq!(first, of(affinity(1, 1, 1, 1), "session-1"));
        assert!(Uuid::parse_str(&first).is_ok(), "{first}");
        for other in [
            of(ada, "session-2"),
            of(affinity(2, 1, 1, 1), "session-1"),
            of(affinity(1, 2, 1, 1), "session-1"),
            of(affinity(1, 1, 2, 1), "session-1"),
            of(affinity(1, 1, 1, 2), "session-1"),
        ] {
            assert_ne!(first, other);
        }
    }

    #[test]
    fn codexs_header_goes_first_then_the_apps_cache_key_then_its_session() {
        let ring = ring();
        let ada = affinity(1, 1, 1, 1);
        let client = ClientSession {
            session: "c".to_owned(),
            ..ClientSession::default()
        };
        let none = HeaderMap::new();
        let with_key = |dialect, input: Value| {
            let mut body = json!({ "model": "m", "prompt_cache_key": "b" });
            body[if dialect == DialectId::OpenAiChat {
                "messages"
            } else {
                "input"
            }] = input;
            asked(dialect, &body)
        };
        let user = json!([{ "role": "user", "content": "Hi" }]);
        let responses = with_key(DialectId::OpenAiResponses, user.clone());
        let chat = with_key(DialectId::OpenAiChat, user.clone());
        let plain = asked(
            DialectId::OpenAiChat,
            &json!({ "model": "m", "messages": user }),
        );
        let from = |id: &str| ada.session(&ring, &codex(id), None, &plain);
        assert_eq!(
            ada.session(&ring, &codex("a"), Some(&client), &responses),
            from("a")
        );
        for req in [&responses, &chat] {
            assert_eq!(ada.session(&ring, &none, Some(&client), req), from("b"));
        }
        assert_eq!(ada.session(&ring, &none, Some(&client), &plain), from("c"));
        assert_eq!(ada.session(&ring, &none, None, &plain), None);
    }

    #[test]
    fn a_turn_state_opens_only_for_the_same_person_project_and_key() {
        let ring = ring();
        let ada = affinity(1, 1, 1, 1);
        let reply = |state: &str| HeaderList::new().with(TURN_STATE, state);
        let sealed = ada.sealed_state(&ring, &reply("state-of-ada")).unwrap();
        assert!(!sealed.contains("state-of-ada"));
        assert!(HeaderValue::from_str(&sealed).is_ok());
        assert_eq!(ada.open(&ring, &sealed).as_deref(), Some("state-of-ada"));
        for other in [
            affinity(2, 1, 1, 1),
            affinity(1, 2, 1, 1),
            affinity(1, 1, 2, 1),
            affinity(1, 1, 1, 2),
        ] {
            assert_eq!(other.open(&ring, &sealed), None);
        }
        assert_eq!(ada.open(&self::ring(), &sealed), None, "another install's");
        let other_use = kaeso_crypto::seal(&ring, b"state-of-ada", &ada.bound_to()).unwrap();
        assert_eq!(ada.open(&ring, &written(&other_use)), None);
    }

    #[test]
    fn an_answer_in_one_piece_names_nothing_either() {
        let ring = ring();
        let ada = affinity(1, 1, 1, 1);
        let hi = asked(
            DialectId::OpenAiResponses,
            &json!({ "model": "m", "input": "Hi" }),
        );
        let mut headers = codex("session-1");
        let handed_out = |state: &str| HeaderList::new().with(TURN_STATE, state);
        let returned = "the-state-the-app-returned";
        let sealed = ada.sealed_state(&ring, &handed_out(returned)).unwrap();
        headers.insert(TURN_STATE, HeaderValue::from_str(&sealed).unwrap());
        let mut sent = HeaderList::new();
        let answer = add_headers(Some(&ada), &ring, &headers, None, &hi, &mut sent);
        assert_eq!(sent.get(TURN_STATE), Some(returned));
        let session = sent.get(SESSION).unwrap();
        let new = "the-state-of-the-next-turn";
        let error = json!({ "error": { "message": format!("{session}, {returned}, {new}") } });
        let mut resp = UpstreamResponse {
            status: 400,
            headers: handed_out(new),
            body: ResponseBody::Full(serde_json::to_vec(&error).unwrap().into()),
        };
        clear(answer, &mut resp);
        let ResponseBody::Full(body) = resp.body else {
            panic!("the body became a stream");
        };
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({ "error": { "message": "[redacted], [redacted], [redacted]" } })
        );
    }

    #[test]
    fn a_request_of_nobody_in_particular_names_nothing_and_its_answer_is_cleared_too() {
        let hi = asked(
            DialectId::OpenAiResponses,
            &json!({ "model": "m", "input": "Hi", "prompt_cache_key": "mine" }),
        );
        let mut sent = HeaderList::new();
        let answer = add_headers(None, &ring(), &codex("session-1"), None, &hi, &mut sent);
        for name in [SESSION, TURN_STATE] {
            assert_eq!(sent.get(name), None, "{name}");
        }
        let event = |key: &str| {
            format!(
                "data: {{\"type\":\"response.created\",\"response\":{{\"prompt_cache_key\":\"{key}\"}}}}\n\n"
            )
        };
        let mut resp = UpstreamResponse {
            status: 200,
            headers: HeaderList::new(),
            body: ResponseBody::Full(event("a-session-of-the-accounts-own").into()),
        };
        clear(answer, &mut resp);
        let ResponseBody::Full(body) = resp.body else {
            panic!("the body became a stream");
        };
        assert_eq!(body, event("mine"));
    }

    #[test]
    fn a_made_up_or_oversized_turn_state_is_left_out() {
        let ring = ring();
        let ada = affinity(1, 1, 1, 1);
        let handed_out = |length: usize| {
            let state = "s".repeat(length);
            ada.sealed_state(&ring, &HeaderList::new().with(TURN_STATE, state.as_str()))
        };
        let longest = (1..MAX_SEALED)
            .rev()
            .find(|n| handed_out(*n).is_some())
            .unwrap();
        assert!(longest >= 1400, "{longest}");
        let sealed = handed_out(longest).unwrap();
        assert!(sealed.len() <= MAX_SEALED, "{}", sealed.len());
        assert_eq!(ada.open(&ring, &sealed), Some("s".repeat(longest)));
        for length in [0, longest + 1, 8192] {
            assert_eq!(handed_out(length), None, "{length}");
        }
        assert_eq!(ada.sealed_state(&ring, &HeaderList::new()), None);
        for made_up in [
            "",
            ".",
            "....",
            "state-of-ada",
            "azE.AAAA.AAAA.AAAA",
            "_w.AAAA.AAAA.AAAA",
            &sealed[1..],
            &sealed[..sealed.len() - 2],
            &"A".repeat(MAX_SEALED + 1),
        ] {
            assert_eq!(ada.open(&ring, made_up), None, "{made_up}");
        }
    }
}
