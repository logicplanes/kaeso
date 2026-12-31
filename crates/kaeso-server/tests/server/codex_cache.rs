#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

//! What a ChatGPT account's prompt cache needs of a conversation: the same bytes at its start, the
//! same session in `session-id`, and the turn state OpenAI handed out.

use crate::common;
use crate::logged_secrets::Captured;
use crate::provider_chatgpt::{Plan, logged_plan, plan};
use crate::usage::SpoolDir;

use std::collections::BTreeMap;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::v1::{Answer, call_app_as, chat, messages};
use kaeso_testkit::guardrail::MockGuardrail;
use kaeso_testkit::mock_provider::Received;
use kaeso_testkit::oauth::Reply;
use kaeso_testkit::otel::MockCollector;
use serde_json::value::RawValue;
use serde_json::{Value, json};

const TUI: &str = "codex-tui/0.180.0 (Debian 13.0.0; x86_64) xterm-256color";
const DESKTOP: &str = "Codex Desktop/0.180.0-alpha.5.1 (Mac OS 26.1.0; arm64) unknown";
const SESSION: &str = "01a2904e-510f-7c40-ae42-2273cb9fdbbd";
const STATE: &str = "turn-state-of-the-first-account";
const TURN_STATE: &str = "x-codex-turn-state";

async fn codex(p: &Plan, key: &str, session: &str, state: Option<&str>) -> Answer {
    let mut headers = vec![
        ("user-agent", TUI),
        ("originator", "codex-tui"),
        ("session-id", session),
        ("thread-id", session),
        ("x-client-request-id", session),
    ];
    headers.extend(state.map(|s| (TURN_STATE, s)));
    let body = json!({
        "model": "openai/gpt-6.2-sol",
        "input": [{ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Hi" }] }],
        "stream": true,
        "store": false,
        "prompt_cache_key": session,
    });
    let r = call_app_as(
        &p.app,
        "/v1/responses",
        Some(key),
        false,
        &headers,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r
}

async fn new_key(p: &Plan, name: &str) -> String {
    p.app
        .post(
            &format!("{}/keys", p.base()),
            json!({ "name": name }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn service_account_key(p: &Plan) -> String {
    let create = async |path: String, body: Value| {
        p.app
            .post(&path, body, Some(&p.owner.cookie))
            .await
            .expect_status(StatusCode::CREATED)
            .body
    };
    let accounts = format!("{}/service-accounts", p.base());
    let account = create(
        accounts.clone(),
        json!({ "name": "build", "role": "developer" }),
    )
    .await;
    let id = account["id"].as_str().unwrap();
    let key = create(format!("{accounts}/{id}/keys"), json!({ "name": "build" })).await;
    key["secret"].as_str().unwrap().to_owned()
}

async fn in_pool(p: &Plan, credential: &str, priority: i16) {
    p.app
        .call(
            Method::PUT,
            &format!("/orgs/{}/credentials/{credential}/projects", p.owner.org_id),
            Some(json!({ "projects": [p.project], "priorities": { p.project.clone(): priority } })),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
}

fn session_of(sent: &Received) -> String {
    let session = sent.header("session-id").unwrap();
    assert!(uuid::Uuid::parse_str(session).is_ok(), "{session}");
    session.to_owned()
}

fn last(p: &Plan) -> Received {
    p.sent().pop().unwrap()
}

// A conversation as Codex 0.180 grows it: each request holds the one before and what came since.
fn conversation() -> Vec<Value> {
    let path = kaeso_testkit::mock_provider::kpp_fixtures()
        .join("openai_responses/requests/codex-developer-resume.json");
    let mut body: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    body["model"] = json!("openai/gpt-6.2-sol");
    let mut input = body["input"].as_array().unwrap().clone();
    input.extend([
        json!({ "type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "gAAAAABo-placeholder-1" }),
        json!({ "type": "function_call", "id": "fc_1", "name": "exec_command", "arguments": "{ \"workdir\":\"/src\",  \"cmd\" : \"ls \\u002d1\" }", "call_id": "call_1" }),
        json!({ "type": "function_call_output", "call_id": "call_1", "output": "Cargo.toml\nREADME.md\n" }),
        json!({ "type": "custom_tool_call", "status": "completed", "id": "ctc_1", "call_id": "call_2", "name": "apply_patch", "input": "*** Begin Patch\n*** End Patch" }),
        json!({ "type": "custom_tool_call_output", "call_id": "call_2", "output": "Done!" }),
        json!({ "type": "message", "role": "assistant", "id": "msg_1", "phase": "final_answer", "content": [{ "type": "output_text", "text": "4817", "annotations": [] }] }),
        json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Thanks." }] }),
    ]);
    [4, 7, 10, 12, 14]
        .into_iter()
        .map(|items| {
            let mut asked = body.clone();
            asked["input"] = json!(input[..items]);
            asked
        })
        .collect()
}

fn items(body: &[u8]) -> Vec<String> {
    let body: BTreeMap<String, &RawValue> = serde_json::from_slice(body).unwrap();
    let input: Vec<&RawValue> = serde_json::from_str(body["input"].get()).unwrap();
    input.into_iter().map(|i| i.get().to_owned()).collect()
}

#[tokio::test]
async fn a_codex_conversation_leaves_as_codex_wrote_it_and_each_request_begins_with_the_last() {
    let p = plan().await;
    let mut before: Vec<String> = Vec::new();
    for asked in conversation() {
        let headers = [("user-agent", TUI), ("session-id", SESSION)];
        let r = call_app_as(
            &p.app,
            "/v1/responses",
            Some(&p.key),
            false,
            &headers,
            Some(asked.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let sent = last(&p);
        let mut want = asked;
        want["model"] = json!("gpt-6.2-sol");
        assert_eq!(sent.json(), want);
        let now = items(&sent.body);
        assert_eq!(now[..before.len()], before[..], "the same bytes again");
        assert!(now.len() > before.len());
        before = now;
    }
    let sessions: Vec<String> = p.sent().iter().map(session_of).collect();
    assert!(sessions.iter().all(|s| *s == sessions[0]), "{sessions:?}");
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_plan_gets_the_session_and_the_turn_state_it_handed_out_and_no_other() {
    let p = plan().await;
    p.oauth.hand_out_turn_state(STATE);
    let first = codex(&p, &p.key, SESSION, None).await;
    let sent = last(&p);
    let session = session_of(&sent);
    assert_ne!(session, SESSION, "the app's own id stays with Kaeso");
    for name in [TURN_STATE, "thread-id", "x-client-request-id", "originator"] {
        assert_eq!(sent.header(name), None, "{name}");
    }
    let sealed = first.header(TURN_STATE).unwrap().to_owned();
    assert!(!sealed.contains(STATE));

    codex(&p, &p.key, SESSION, Some(&sealed)).await;
    assert_eq!(last(&p).header(TURN_STATE), Some(STATE));
    assert_eq!(session_of(&last(&p)), session);

    p.oauth.end_access_tokens();
    codex(&p, &p.key, SESSION, Some(&sealed)).await;
    assert_eq!(p.oauth.refreshes(), 1);
    assert_eq!(last(&p).header(TURN_STATE), Some(STATE));
    assert_eq!(
        session_of(&last(&p)),
        session,
        "a renewed token changes nothing"
    );

    for made_up in [STATE, "", "a.b.c.d", &sealed[1..], &"A".repeat(7000)] {
        codex(&p, &p.key, SESSION, Some(made_up)).await;
        assert_eq!(last(&p).header(TURN_STATE), None, "{made_up}");
        assert_eq!(session_of(&last(&p)), session);
    }

    codex(&p, &p.key, "01a2905f-0000-7000-8000-00000000beef", None).await;
    assert_ne!(session_of(&last(&p)), session, "another conversation");

    let grace = new_key(&p, "Grace").await;
    codex(&p, &grace, SESSION, Some(&sealed)).await;
    assert_ne!(
        session_of(&last(&p)),
        session,
        "two people whose apps send one id are two sessions"
    );
    assert_eq!(last(&p).header(TURN_STATE), None);

    let build = service_account_key(&p).await;
    let first = codex(&p, &build, SESSION, None).await;
    let of_build = session_of(&last(&p));
    assert_ne!(
        of_build, session,
        "a service account is a caller of its own"
    );
    codex(&p, &build, SESSION, first.header(TURN_STATE)).await;
    assert_eq!(session_of(&last(&p)), of_build);
    assert_eq!(last(&p).header(TURN_STATE), Some(STATE));

    p.oauth.hand_out_turn_state(&"s".repeat(2000));
    let long = codex(&p, &p.key, SESSION, None).await;
    assert_eq!(
        long.header(TURN_STATE),
        None,
        "too long for a reply's headers"
    );
    p.services.cleanup().await;
}

#[tokio::test]
async fn every_app_that_names_its_conversation_has_one_session_there() {
    let p = plan().await;
    p.oauth.hand_out_turn_state(STATE);
    codex(&p, &p.key, SESSION, None).await;
    let session = session_of(&last(&p));
    let ask = |path: &'static str, anthropic, headers: &'static [(&str, &str)], body| {
        let p = &p;
        async move {
            let r = call_app_as(&p.app, path, Some(&p.key), anthropic, headers, Some(body)).await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.text());
            (r, last(p))
        }
    };
    let whole = json!({ "model": "openai/gpt-6.2-sol", "input": "Hi" });
    let (r, sent) = ask(
        "/v1/responses",
        false,
        &[("user-agent", DESKTOP), ("session-id", SESSION)],
        whole.clone(),
    )
    .await;
    assert_eq!(session_of(&sent), session);
    assert!(!r.text().contains(&session), "{}", r.text());
    assert!(
        r.header(TURN_STATE).is_some(),
        "a whole reply hands it out too"
    );

    let mut keyed = chat("openai/gpt-6.2-sol", "Hi");
    keyed["prompt_cache_key"] = json!(SESSION);
    let (r, sent) = ask("/v1/chat/completions", false, &[], keyed).await;
    assert_eq!(session_of(&sent), session);
    assert_eq!(sent.json()["prompt_cache_key"], SESSION);
    assert_eq!(r.header(TURN_STATE), None, "only Responses apps know it");

    let hi = messages("openai/gpt-6.2-sol", "Hi");
    let claude: &[(&str, &str)] = &[("x-claude-code-session-id", SESSION)];
    let (r, sent) = ask("/v1/messages", true, claude, hi.clone()).await;
    assert_eq!(session_of(&sent), session);
    assert_eq!(sent.header("x-claude-code-session-id"), None);
    assert_eq!(r.header(TURN_STATE), None);

    let (_, sent) = ask("/v1/messages", true, &[], hi).await;
    assert_eq!(sent.header("session-id"), None, "nothing names it");
    let other: &[(&str, &str)] = &[
        ("user-agent", "my-app/1.0"),
        ("session-id", "a-web-session"),
    ];
    let (_, sent) = ask("/v1/responses", false, other, whole).await;
    assert_eq!(
        sent.header("session-id"),
        None,
        "a common name, not Codex's"
    );
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_conversation_that_moves_to_an_api_key_takes_neither_along_and_finds_them_again() {
    let p = plan().await;
    p.api_key_behind_it().await;
    p.oauth.hand_out_turn_state(STATE);
    let first = codex(&p, &p.key, SESSION, None).await;
    let session = session_of(&last(&p));
    let sealed = first.header(TURN_STATE).unwrap().to_owned();

    p.oauth.reply_with(Reply::UsageLimit);
    for _ in 0..2 {
        let r = codex(&p, &p.key, SESSION, Some(&sealed)).await;
        assert_eq!(r.header(TURN_STATE), None);
    }
    let elsewhere = p.api.received();
    assert_eq!(elsewhere.len(), 2);
    for sent in &elsewhere {
        for name in ["session-id", TURN_STATE] {
            assert_eq!(sent.header(name), None, "{name}");
        }
    }

    p.oauth.reply_with(Reply::Text);
    p.app.clock.advance(time::Duration::minutes(6));
    codex(&p, &p.key, SESSION, Some(&sealed)).await;
    assert_eq!(p.api.received().len(), 2);
    assert_eq!(session_of(&last(&p)), session);
    assert_eq!(last(&p).header(TURN_STATE), Some(STATE));
    p.services.cleanup().await;
}

#[tokio::test]
async fn with_two_accounts_in_a_pool_a_conversation_stays_on_one() {
    let p = plan().await;
    let second =
        common::sign_in_chatgpt(&p.app, &p.owner, &p.oauth, "Second", "grace@example.com").await;
    in_pool(&p, &p.credential, 1).await;
    in_pool(&p, second["id"].as_str().unwrap(), 1).await;
    let mut accounts = std::collections::BTreeSet::new();
    for n in 0..64 {
        if n > 3 && accounts.len() == 2 {
            break;
        }
        let key = new_key(&p, &format!("person {n}")).await;
        let mut routes = std::collections::BTreeSet::new();
        for _ in 0..3 {
            codex(&p, &key, SESSION, None).await;
            let sent = last(&p);
            let account = sent.header("authorization").unwrap().to_owned();
            accounts.insert(account.clone());
            routes.insert((account, session_of(&sent)));
        }
        assert_eq!(routes.len(), 1, "one account and one session");
    }
    assert_eq!(accounts.len(), 2, "both accounts have people");
    p.services.cleanup().await;
}

// Every row of every table, by table.
async fn stored(app: &common::App) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let pg = &app.state.pg;
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT tablename::text FROM pg_tables WHERE schemaname = 'public'")
            .fetch_all(pg)
            .await
            .unwrap();
    for table in tables {
        let rows: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT string_agg(to_jsonb(t)::text, ' ') FROM \"{table}\" t"
        )))
        .fetch_one(pg)
        .await
        .unwrap();
        found.push((format!("Postgres {table}"), rows.unwrap_or_default()));
    }
    let ch = app.state.clickhouse.as_ref().unwrap().client();
    let tables: Vec<String> = ch
        .query("SELECT name FROM system.tables WHERE database = currentDatabase() AND engine NOT LIKE '%View'")
        .fetch_all()
        .await
        .unwrap();
    for table in tables {
        let rows = ch
            .query(&format!("SELECT * FROM `{table}`"))
            .fetch_bytes("JSONEachRow")
            .unwrap()
            .collect()
            .await
            .unwrap();
        found.push((
            format!("ClickHouse {table}"),
            String::from_utf8_lossy(&rows).into_owned(),
        ));
    }
    found
}

// The request log keeps the app's own id, to show a conversation's requests together.
fn without_the_apps_session(rows: &str) -> String {
    rows.lines()
        .map(|row| {
            let mut row: Value = serde_json::from_str(row).unwrap();
            let kept = row.as_object_mut().unwrap().remove("client_session_id");
            assert!(kept.is_some(), "{row}");
            row.to_string()
        })
        .collect()
}

// A plan of which everything Kaeso keeps of a request, or sends on, can be read.
struct Watched {
    p: Plan,
    collector: MockCollector,
    spool: SpoolDir,
    logs: Captured,
    _logging: Option<tracing::subscriber::DefaultGuard>,
}

impl Watched {
    async fn start() -> Watched {
        let logs = Captured::default();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(logs.clone())
            .finish();
        // In a process of its own the test hears every thread, otherwise only its own.
        let logging = if std::env::var_os("NEXTEST").is_some() {
            tracing::subscriber::set_global_default(subscriber).unwrap();
            None
        } else {
            Some(tracing::subscriber::set_default(subscriber))
        };
        let collector = MockCollector::start().await;
        let spool = SpoolDir::new();
        let p = logged_plan(&[
            ("KAESO_OTEL_ENDPOINT", collector.base_url.as_str()),
            ("KAESO_OTEL_CONTENT", "on"),
            ("KAESO_USAGE_SPOOL_DIR", spool.path()),
            ("KAESO_GUARDRAILS_ALLOWED_NETWORKS", "127.0.0.0/8"),
        ])
        .await;
        kaeso_server::services::usage::spool::spawn_journal(&p.app.state);
        p.oauth.hand_out_turn_state(STATE);
        Watched {
            p,
            collector,
            spool,
            logs,
            _logging: logging,
        }
    }

    async fn ask(&self, key: &str, stream: bool, state: Option<&str>) -> Answer {
        self.ask_for("openai/gpt-6.2-sol", key, stream, state).await
    }

    async fn ask_for(&self, model: &str, key: &str, stream: bool, state: Option<&str>) -> Answer {
        let mut headers = vec![("user-agent", TUI), ("session-id", SESSION)];
        headers.extend(state.map(|s| (TURN_STATE, s)));
        let body = json!({ "model": model, "input": "Hi", "stream": stream });
        let app = &self.p.app;
        call_app_as(app, "/v1/responses", Some(key), false, &headers, Some(body)).await
    }

    // What lies in each place, by the place.
    async fn places(&self) -> Vec<(String, String)> {
        let state = &self.p.app.state;
        state.in_flight.settled().await;
        let journal = || {
            let files = self.spool.files();
            let read = |f: &std::path::PathBuf| std::fs::read_to_string(f).unwrap_or_default();
            files.iter().map(read).collect::<String>()
        };
        common::eventually("the journal has the usage", || async {
            journal().contains("gpt-6.2-sol")
        })
        .await;
        let mut places = vec![("the usage journal".to_owned(), journal())];
        kaeso_server::services::usage::flush(state).await.unwrap();
        kaeso_server::services::logs::flush_all(state, Duration::from_secs(10)).await;
        assert!(kaeso_server::services::otel::flush_all(state, Duration::from_secs(10)).await > 0);
        let traces: Vec<Value> = self
            .collector
            .exports()
            .into_iter()
            .map(|e| e.body)
            .collect();
        places.push(("the traces".to_owned(), json!(traces).to_string()));
        for (name, rows) in stored(&self.p.app).await {
            let rows = match name.as_str() {
                "ClickHouse request_log" => without_the_apps_session(&rows),
                _ => rows,
            };
            places.push((name, rows));
        }
        places.push(("the gateway's log".to_owned(), self.logs.text()));
        places
    }

    // Every name of a conversation that lies somewhere, and where.
    fn found(&self, places: &[(String, String)]) -> Vec<String> {
        let mut names = vec![("the app's session", SESSION.to_owned())];
        for sent in self.p.sent() {
            names.push(("the session at OpenAI", session_of(&sent)));
        }
        names.push(("the turn state", STATE.to_owned()));
        names.dedup();
        let mut found = Vec::new();
        for (place, text) in places {
            for (what, name) in &names {
                if text.contains(name) {
                    found.push(format!("{what} in {place}"));
                }
            }
        }
        found
    }
}

fn holds(places: &[(String, String)], place: &str, text: &str) {
    let (_, all) = places.iter().find(|(name, _)| name == place).unwrap();
    assert!(all.contains(text), "{place} without {text}: {all}");
}

// The text a stream's app puts together.
fn pieces(stream: &str) -> String {
    stream
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str::<Value>(d).ok())
        .filter_map(|e| e["delta"].as_str().map(str::to_owned))
        .collect()
}

const NOTHING: [String; 0] = [];

#[tokio::test]
async fn what_names_a_conversation_at_openai_is_in_nothing_kaeso_keeps_or_sends_on() {
    let w = Watched::start().await;
    let mut sealed = String::new();
    let (mut replies, mut errors) = (String::new(), String::new());
    let mut requests = Vec::new();
    for (reply, stream) in [
        (Reply::TextAmongOtherEvents, true),
        (Reply::TextAmongOtherEvents, true),
        (Reply::TextAmongOtherEvents, false),
        (Reply::QuotesHeaders, true),
        (Reply::QuotesHeadersAtLength, true),
        (Reply::QuotesHeadersInStream, true),
        (Reply::QuotesHeadersInStream, false),
        (Reply::QuotesHeadersAfterOutput, true),
    ] {
        let fails = !matches!(reply, Reply::TextAmongOtherEvents);
        w.p.oauth.reply_with(reply);
        let state = (!sealed.is_empty()).then_some(sealed.as_str());
        let r = w.ask(&w.p.key, stream, state).await;
        requests.push(r.header("kaeso-request-id").unwrap().to_owned());
        if fails {
            assert!(r.text().contains("No session [redacted]"), "{}", r.text());
            errors.push_str(&r.text());
        } else {
            assert_eq!(r.status, StatusCode::OK, "{}", r.text());
            sealed = r.header(TURN_STATE).unwrap().to_owned();
            replies.push_str(&r.text());
        }
    }
    assert_eq!(last(&w.p).header(TURN_STATE), Some(STATE));
    // Both would be found: this is what OpenAI got and repeated.
    let sent = format!("{} {STATE}", session_of(&last(&w.p)));
    let found = w.found(&[("a control".to_owned(), sent)]);
    assert_eq!(found.len(), 2, "{found:?}");

    let mut places = w.places().await;
    places.push(("the replies".to_owned(), replies));
    places.push(("the error answers".to_owned(), errors));
    // Each was really read.
    let said = "How can I assist you";
    let refused = "No session [redacted] with turn state [redacted].";
    holds(&places, "the traces", said);
    holds(&places, "the traces", refused);
    holds(&places, "the replies", said);
    holds(&places, "the replies", "response.metadata");
    for request in &requests {
        holds(&places, "the gateway's log", request);
    }
    holds(&places, "ClickHouse request_log", refused);
    holds(&places, "ClickHouse request_content", said);
    holds(&places, "ClickHouse request_content", "response.metadata");
    holds(&places, "Postgres provider_credentials", "Ada's plan");
    assert_eq!(w.found(&places), NOTHING);
    assert!(!places.iter().any(|(_, text)| text.contains(&sealed)));
    w.p.services.cleanup().await;
}

#[tokio::test]
async fn a_cached_reply_tells_the_next_person_nothing_of_the_first_ones_conversation() {
    let w = Watched::start().await;
    w.p.app
        .call(
            Method::PATCH,
            &format!("{}/response-cache", w.p.base()),
            Some(json!({ "enabled": true })),
            Some(&w.p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let grace = new_key(&w.p, "Grace").await;
    let mut replies = String::new();
    for (key, verdict) in [(&w.p.key, "miss"), (&grace, "hit")] {
        let r = w.ask(key, false, None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(r.header("kaeso-cache"), Some(verdict));
        assert_eq!(r.header(TURN_STATE).is_some(), verdict == "miss");
        replies.push_str(&r.text());
        w.p.app.state.in_flight.settled().await;
    }
    assert_eq!(w.p.sent().len(), 1);
    let mut places = w.places().await;
    places.push(("the replies".to_owned(), replies));
    let kept = &places
        .iter()
        .find(|(n, _)| n == "ClickHouse request_content");
    assert_eq!(kept.unwrap().1.matches("How can I assist you").count(), 2);
    assert_eq!(w.found(&places), NOTHING);
    w.p.services.cleanup().await;
}

#[tokio::test]
async fn a_guardrail_service_is_told_nothing_of_the_conversation() {
    let w = Watched::start().await;
    let service = MockGuardrail::start().await;
    let guardrails = format!("/orgs/{}/guardrails", w.p.owner.org_id);
    let cookie = Some(w.p.owner.cookie.as_str());
    let checks = json!({ "name": "Checks", "url": service.url("/check"), "phases": ["reply"], "streams": "hold" });
    let made = w.p.app.post(&guardrails, checks, cookie).await;
    let id = made.expect_status(StatusCode::CREATED).body["guardrail"]["id"].clone();
    w.p.app
        .call(
            Method::PUT,
            &format!("{guardrails}/projects"),
            Some(json!({ "project": w.p.project, "guardrails": [id] })),
            cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    w.p.oauth.reply_with(Reply::TextAmongOtherEvents);
    for stream in [false, true] {
        let r = w.ask(&w.p.key, stream, None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let said = if stream { pieces(&r.text()) } else { r.text() };
        assert!(said.contains("How can I assist you"), "{}", r.text());
    }
    let asked = service.seen();
    assert_eq!(asked.len(), 2);
    let mut places = w.places().await;
    for (n, asked) in asked.iter().enumerate() {
        let place = format!("what the service got of reply {n}");
        places.push((place.clone(), asked.body.to_string()));
        holds(&places, &place, "How can I assist you");
    }
    assert_eq!(w.found(&places), NOTHING);
    w.p.services.cleanup().await;
}

#[tokio::test]
async fn a_request_that_falls_back_keeps_nothing_of_the_conversation_it_left() {
    let w = Watched::start().await;
    w.p.alias_with_fallback("either", 30).await;
    let first = w.ask_for("either", &w.p.key, true, None).await;
    let sealed = first.header(TURN_STATE).unwrap().to_owned();
    w.p.oauth.reply_with(Reply::LimitQuotesHeaders);
    for stream in [true, false] {
        w.p.app.clock.advance(time::Duration::hours(6));
        let r = w.ask_for("either", &w.p.key, stream, Some(&sealed)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
        assert_eq!(r.header(TURN_STATE), None);
    }
    assert_eq!(last(&w.p).header(TURN_STATE), Some(STATE));
    assert_eq!(w.p.sent().len(), 3);
    for sent in w.p.api.received() {
        for name in ["session-id", TURN_STATE] {
            assert_eq!(sent.header(name), None, "{name}");
        }
    }
    let places = w.places().await;
    holds(&places, "ClickHouse request_log", "claude-haiku-4-5");
    assert_eq!(w.found(&places), NOTHING);
    w.p.services.cleanup().await;
}

#[tokio::test]
async fn an_app_reads_its_own_cache_key_in_a_reply_and_none_when_it_sent_none() {
    let p = plan().await;
    p.oauth.reply_with(Reply::TextAmongOtherEvents);
    let path = kaeso_testkit::mock_provider::kpp_fixtures()
        .join("openai_responses/streams/text-basic-stream.sse");
    let stream = std::fs::read_to_string(path).unwrap();
    let last_event = stream.trim_end().lines().last().unwrap();
    let completed: Value = serde_json::from_str(&last_event["data: ".len()..]).unwrap();
    for own in [None, Some("the app's own")] {
        let mut body = json!({ "model": "openai/gpt-6.2-sol", "input": "Hi" });
        let mut want = completed["response"].clone();
        if let Some(own) = own {
            body["prompt_cache_key"] = json!(own);
            want["prompt_cache_key"] = json!(own);
        }
        let headers = [("user-agent", TUI), ("session-id", SESSION)];
        let ask = |body: Value| {
            let headers = &headers;
            let p = &p;
            async move {
                let path = "/v1/responses";
                call_app_as(&p.app, path, Some(&p.key), false, headers, Some(body)).await
            }
        };
        let whole = ask(body.clone()).await;
        assert_eq!(whole.status, StatusCode::OK, "{}", whole.text());
        let got: Value = serde_json::from_slice(&whole.body).unwrap();
        assert_eq!(got["prompt_cache_key"], want["prompt_cache_key"]);
        assert_eq!(got.get("response"), None, "{got}");
        assert_eq!(got["output"].as_array().unwrap().len(), 1, "{got}");
        assert_eq!(got["created_at"], want["created_at"]);
        assert_eq!(got["instructions"], want["instructions"]);
        assert_eq!(got["output"][0]["content"], want["output"][0]["content"]);

        body["stream"] = json!(true);
        let streamed = ask(body).await;
        let responses: Vec<Value> = streamed
            .text()
            .lines()
            .filter_map(|l| l.strip_prefix("data: "))
            .map(|d| serde_json::from_str::<Value>(d).unwrap())
            .filter_map(|mut e| e.get_mut("response").map(Value::take))
            .collect();
        assert_eq!(responses.len(), 4, "{}", streamed.text());
        for response in responses {
            let key = response.get("prompt_cache_key").and_then(Value::as_str);
            assert_eq!(key, own, "{response}");
        }
    }
    p.services.cleanup().await;
}

#[tokio::test]
async fn an_api_keys_reply_keeps_the_cache_key_openai_wrote_into_it() {
    let p = plan().await;
    p.api_key_behind_it().await;
    p.oauth.reply_with(Reply::UsageLimit);
    let headers = [("user-agent", TUI), ("session-id", SESSION)];
    for (fixture, stream, key) in [
        (
            "recorded-sampling-and-ids",
            false,
            json!("kaeso-tenant-42:geo-bot:v3"),
        ),
        ("recorded-text-basic-stream", true, Value::Null),
    ] {
        let body = json!({
            "model": "openai/gpt-6.2-sol",
            "input": format!("Hi [mock:fixture={fixture}]"),
            "stream": stream,
            "prompt_cache_key": "the app's own",
        });
        let path = "/v1/responses";
        let r = call_app_as(&p.app, path, Some(&p.key), false, &headers, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let responses: Vec<Value> = if stream {
            let text = r.text();
            text.lines()
                .filter_map(|l| l.strip_prefix("data: "))
                .filter_map(|d| serde_json::from_str::<Value>(d).ok())
                .filter_map(|mut e| e.get_mut("response").map(Value::take))
                .collect()
        } else {
            vec![serde_json::from_slice(&r.body).unwrap()]
        };
        assert!(!responses.is_empty(), "{}", r.text());
        for response in responses {
            assert_eq!(response.get("prompt_cache_key"), Some(&key), "{response}");
        }
    }
    assert_eq!(p.api.received().len(), 2);
    p.services.cleanup().await;
}
