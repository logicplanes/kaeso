use time::OffsetDateTime;
use uuid::Uuid;

use super::*;

fn snap(n: i64) -> Snap {
    Snap {
        id: Uuid::now_v7(),
        org: Uuid::nil(),
        project: Uuid::nil(),
        started_at: OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(n),
        elapsed_ms: 1000,
        phase: Phase::Waiting,
        tries: 1,
        key: Some(Uuid::from_u128(7)),
        user: Some(Uuid::from_u128(8)),
        service_account: None,
        source: "api".into(),
        client: "codex".into(),
        client_name: None,
        client_version: None,
        endpoint: "responses".into(),
        ingress: "openai_responses".into(),
        egress: Some("anthropic_messages".into()),
        requested_model: Some("fast".into()),
        model: Some("claude-haiku-4-5".into()),
        provider: Some("anthropic".into()),
        alias: Some("fast".into()),
        stream: true,
        tags: vec!["eval-42".into()],
        client_session: None,
        workspace: None,
        first_output_ms: None,
        input_tokens: Some(1200),
        output_tokens: 0,
        status: None,
        duration_ms: None,
    }
}

fn ended(mut s: Snap, status: u16) -> Snap {
    s.status = Some(status);
    s.duration_ms = Some(2500);
    s
}

fn ids<'a>(ids: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    ids.into_iter().cloned().collect()
}

fn id(s: &Snap) -> String {
    RequestId::from_uuid(s.id).to_string()
}

#[test]
fn the_first_event_names_every_running_request_and_then_only_changes_follow() {
    let f = Filter::default();
    let mut told = Told::default();
    let (a, b) = (snap(2), snap(1));
    let first = told.event(&f, &[a.clone(), b.clone()]).unwrap();
    assert_eq!(first.kind, RunningEventKind::Snapshot);
    assert_eq!(ids(first.running.iter().map(|r| &r.id)), [id(&a), id(&b)]);
    assert_eq!(first.total, 2);
    let v = &first.running[0];
    assert_eq!(v.key_id.map(|k| k.uuid()), a.key);
    assert_eq!(
        (
            v.principal_kind.as_str(),
            v.client.as_deref(),
            v.client_name.as_deref()
        ),
        ("user", Some("codex"), Some("Codex")),
        "an earlier gateway's request has no name of its own"
    );
    assert_eq!(
        (
            v.model.as_str(),
            v.provider.as_str(),
            v.egress_dialect.as_str()
        ),
        ("claude-haiku-4-5", "anthropic", "anthropic_messages")
    );

    assert!(
        told.event(&f, &[a.clone(), b.clone()]).is_none(),
        "nothing changed, nothing sent"
    );

    let mut streaming = a.clone();
    streaming.output_tokens = 40;
    let progress = told.event(&f, &[streaming.clone(), b.clone()]).unwrap();
    assert_eq!(progress.kind, RunningEventKind::Update);
    assert!(progress.running.is_empty() && progress.ended.is_empty());
    assert_eq!(
        progress.progress,
        [RunningProgressView {
            id: id(&a),
            output_tokens: 40
        }]
    );

    streaming.phase = Phase::ToolCall;
    streaming.first_output_ms = Some(300);
    streaming.output_tokens = 55;
    let changed = told.event(&f, &[streaming.clone(), b.clone()]).unwrap();
    assert!(changed.progress.is_empty());
    assert_eq!(changed.running.len(), 1);
    assert_eq!(
        (changed.running[0].phase, changed.running[0].output_tokens),
        (Phase::ToolCall, 55)
    );

    let end = told.event(&f, &[ended(streaming, 200), b.clone()]).unwrap();
    assert_eq!(
        end.ended,
        [RunningEndView {
            id: id(&a),
            status: Some(200),
            duration_ms: Some(2500)
        }]
    );
    assert_eq!(end.total, 1);

    let left = told.event(&f, &[]).unwrap();
    assert_eq!(
        left.ended,
        [RunningEndView {
            id: id(&b),
            status: None,
            duration_ms: None
        }]
    );
    assert_eq!(left.total, 0);
}

#[test]
fn a_request_that_ran_between_two_events_is_told_as_ended_once() {
    let f = Filter::default();
    let mut told = Told::default();
    let quick = snap(1);
    let before = ended(snap(0), 200);
    told.event(&f, std::slice::from_ref(&before)).unwrap();
    let event = told
        .event(&f, &[ended(quick.clone(), 429), before.clone()])
        .unwrap();
    assert_eq!(
        event.ended,
        [RunningEndView {
            id: id(&quick),
            status: Some(429),
            duration_ms: Some(2500)
        }]
    );
    assert!(told.event(&f, &[ended(quick, 429), before]).is_none());
}

#[test]
fn events_name_the_newest_and_count_them_all() {
    let f = Filter::default();
    let mut told = Told::default();
    let snaps: Vec<Snap> = (0..150).rev().map(snap).collect();
    let first = told.event(&f, &snaps).unwrap();
    assert_eq!((first.running.len(), first.total), (MOST, 150));
    assert_eq!(first.running[0].id, id(&snaps[0]));
    let rest: Vec<Snap> = snaps[60..].to_vec();
    let next = told.event(&f, &rest).unwrap();
    assert_eq!(next.total, 90);
    assert_eq!(next.ended.len(), 60);
    assert_eq!(
        next.running.len(),
        150 - MOST,
        "the older ones move up into the list"
    );
}

#[test]
fn a_request_from_two_places_counts_once() {
    let f = Filter::default();
    let a = snap(1);
    let event = Told::default().event(&f, &[a.clone(), a]).unwrap();
    assert_eq!((event.running.len(), event.total), (1, 1));
}

#[test]
fn filters_on_how_a_request_ended_keep_no_running_request() {
    let s = snap(1);
    let outcome_filters = [
        Filter {
            status: Some(200),
            ..Filter::default()
        },
        Filter {
            failed: Some(false),
            ..Filter::default()
        },
        Filter {
            error_kind: Some("rate_limited".into()),
            ..Filter::default()
        },
        Filter {
            response_cache: Some("hit".into()),
            ..Filter::default()
        },
        Filter {
            min_duration_ms: Some(1),
            ..Filter::default()
        },
        Filter {
            fell_back: Some(false),
            ..Filter::default()
        },
        Filter {
            min_cost: Some("0".into()),
            ..Filter::default()
        },
        Filter {
            error_message: Some("quota".into()),
            ..Filter::default()
        },
        Filter {
            guardrail_action: Some("allow".into()),
            ..Filter::default()
        },
        Filter {
            score: Some(kaeso_store::clickhouse::logs::ScoreFilter {
                name: None,
                min: Some(0.0),
                max: None,
            }),
            ..Filter::default()
        },
    ];
    for f in outcome_filters {
        assert!(!matches(&f, &s), "{f:?}");
    }
    let first = Told::default()
        .event(
            &Filter {
                status: Some(200),
                ..Filter::default()
            },
            &[s],
        )
        .unwrap();
    assert!(first.running.is_empty());
    assert_eq!((first.kind, first.total), (RunningEventKind::Snapshot, 0));
}

#[test]
fn the_request_logs_other_filters_apply_as_they_do_there() {
    let s = snap(10);
    let at = |n| Some(OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(n));
    let keeps = [
        Filter::default(),
        Filter {
            from: at(10),
            to: at(11),
            ..Filter::default()
        },
        Filter {
            key: s.key,
            ..Filter::default()
        },
        Filter {
            principal: s.user,
            ..Filter::default()
        },
        Filter {
            model: Some("claude-haiku-4-5".into()),
            provider: Some("anthropic".into()),
            ..Filter::default()
        },
        Filter {
            alias: Some("fast".into()),
            requested_model: Some("fast".into()),
            ..Filter::default()
        },
        Filter {
            stream: Some(true),
            source: Some("api".into()),
            ..Filter::default()
        },
        Filter {
            ingress_dialect: Some("openai_responses".into()),
            egress_dialect: Some("anthropic_messages".into()),
            ..Filter::default()
        },
        Filter {
            endpoint: Some("responses".into()),
            tag: Some("eval-42".into()),
            client: Some("codex".into()),
            ..Filter::default()
        },
        Filter {
            source_id: Some(Uuid::nil()),
            ..Filter::default()
        },
    ];
    for f in keeps {
        assert!(matches(&f, &s), "{f:?}");
    }
    let drops = [
        Filter {
            from: at(11),
            ..Filter::default()
        },
        Filter {
            to: at(10),
            ..Filter::default()
        },
        Filter {
            key: Some(Uuid::from_u128(1)),
            ..Filter::default()
        },
        Filter {
            principal: Some(Uuid::from_u128(1)),
            ..Filter::default()
        },
        Filter {
            model: Some("gpt-5".into()),
            ..Filter::default()
        },
        Filter {
            provider: Some("openai".into()),
            ..Filter::default()
        },
        Filter {
            alias: Some("slow".into()),
            ..Filter::default()
        },
        Filter {
            stream: Some(false),
            ..Filter::default()
        },
        Filter {
            source: Some("playground".into()),
            ..Filter::default()
        },
        Filter {
            ingress_dialect: Some("openai_chat".into()),
            ..Filter::default()
        },
        Filter {
            endpoint: Some("chat/completions".into()),
            ..Filter::default()
        },
        Filter {
            tag: Some("other".into()),
            ..Filter::default()
        },
        Filter {
            client: Some("claude-code".into()),
            ..Filter::default()
        },
        Filter {
            source_id: Some(Uuid::from_u128(3)),
            ..Filter::default()
        },
    ];
    for f in drops {
        assert!(!matches(&f, &s), "{f:?}");
    }
    let mut starting = snap(10);
    starting.model = None;
    starting.service_account = Some(Uuid::from_u128(9));
    starting.user = None;
    assert!(!matches(
        &Filter {
            model: Some("claude-haiku-4-5".into()),
            ..Filter::default()
        },
        &starting
    ));
    assert!(matches(
        &Filter {
            principal: Some(Uuid::from_u128(9)),
            ..Filter::default()
        },
        &starting
    ));
    assert_eq!(view(&starting).principal_kind, "service_account");
}

#[test]
fn a_client_sessions_filters_keep_only_its_running_requests() {
    let mut s = snap(10);
    s.client_session = Some(crate::model_api::client_session::ClientSession {
        session: "session-1".into(),
        prompt: Some("prompt-1".into()),
        agent: Some("agent-1".into()),
        parent_agent: None,
        agent_type: Some("Explore".into()),
        request_class: Some("subagent".into()),
    });
    let keeps = Filter {
        client_session: Some("session-1".into()),
        client_prompt: Some("prompt-1".into()),
        client_agent: Some("agent-1".into()),
        client_request_class: Some("subagent".into()),
        ..Filter::default()
    };
    assert!(matches(&keeps, &s));
    for drops in [
        Filter {
            client_session: Some("session-2".into()),
            ..Filter::default()
        },
        Filter {
            client_prompt: Some("prompt-2".into()),
            ..Filter::default()
        },
        Filter {
            client_agent: Some("agent-2".into()),
            ..Filter::default()
        },
        Filter {
            client_request_class: Some("main".into()),
            ..Filter::default()
        },
    ] {
        assert!(!matches(&drops, &s), "{drops:?}");
    }
    assert!(!matches(&keeps, &snap(10)), "a request without a session");
}

#[test]
fn a_repository_and_branch_keep_only_their_running_requests() {
    let mut s = snap(10);
    s.workspace = Some(crate::model_api::client_session::Workspace {
        repository: Some("git.example.com/acme/shop".into()),
        branch: Some("main".into()),
    });
    let keeps = Filter {
        repository: Some("git.example.com/acme/shop".into()),
        branch: Some("main".into()),
        ..Filter::default()
    };
    assert!(matches(&keeps, &s));
    for drops in [
        Filter {
            repository: Some("git.example.com/acme/site".into()),
            ..Filter::default()
        },
        Filter {
            branch: Some("feat/totals".into()),
            ..Filter::default()
        },
    ] {
        assert!(!matches(&drops, &s), "{drops:?}");
    }
    assert!(
        !matches(&keeps, &snap(10)),
        "a request without a repository"
    );
}

#[test]
fn events_are_server_sent_events_of_their_kind() {
    let event = Told::default().event(&Filter::default(), &[]).unwrap();
    let text = String::from_utf8(sse(&event).to_vec()).unwrap();
    assert_eq!(
        text,
        "event: snapshot\ndata: {\"kind\":\"snapshot\",\"running\":[],\"progress\":[],\"ended\":[],\"total\":0}\n\n"
    );
}
