use std::collections::BTreeSet;

use kaeso_codecs::HeaderList;
use serde_json::json;
use uuid::Uuid;

use super::*;

fn id(n: u128) -> CatalogueModelId {
    CatalogueModelId::from_uuid(Uuid::from_u128(n))
}

fn route(value: serde_json::Value) -> Step {
    serde_json::from_value(value).unwrap()
}

fn m(n: u128) -> String {
    id(n).to_string()
}

struct World {
    headers: HeaderList,
    uses: BTreeSet<Feature>,
    format: AppFormat,
    input_tokens: u64,
    key: Option<ApiKeyId>,
    request: Uuid,
    caller: Option<Uuid>,
    scores: Scores,
    labels: Labels,
}

impl World {
    fn new() -> World {
        World {
            headers: HeaderList::new(),
            uses: BTreeSet::new(),
            format: AppFormat::OpenaiChat,
            input_tokens: 100,
            key: None,
            request: Uuid::from_u128(7),
            caller: None,
            scores: Scores::default(),
            labels: Labels::new(),
        }
    }

    fn facts(&self) -> Facts<'_> {
        Facts {
            alias: Uuid::from_u128(42),
            request: self.request,
            caller: self.caller,
            format: Some(self.format),
            headers: &self.headers,
            uses: &self.uses,
            input_tokens: self.input_tokens,
            scores: &self.scores,
            labels: &self.labels,
            key: self.key,
            member: None,
            service_account: None,
        }
    }
}

fn planned(step: &Step, w: &World) -> Vec<(CatalogueModelId, String)> {
    step.plan(&w.facts())
        .into_iter()
        .map(|p| (p.step.model, p.path))
        .collect()
}

#[test]
fn a_model_step_reads_with_its_defaults_and_writes_them_back() {
    let step = route(json!({ "type": "model", "model": m(1) }));
    assert_eq!(step, Step::model(id(1)));
    assert_eq!(
        serde_json::to_value(&step).unwrap(),
        json!({
            "type": "model",
            "model": m(1),
            "fallback": null,
            "fall_back_on": ["unavailable", "limited", "unsupported"],
            "timeout_seconds": null
        })
    );
}

#[test]
fn unknown_fields_and_types_are_refused() {
    for bad in [
        json!({ "type": "model", "model": m(1), "attempts": 3 }),
        json!({ "type": "loop", "model": m(1) }),
        json!({ "type": "condition", "match": "all", "rules": [{ "field": "colour", "op": "in", "value": [] }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
        json!({ "type": "model", "model": "openai/gpt-5" }),
        json!({ "type": "split", "by": "moon", "branches": [] }),
    ] {
        assert!(
            serde_json::from_value::<Step>(bad.clone()).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn a_full_route_round_trips_through_json() {
    let value = json!({
        "type": "condition",
        "match": "any",
        "rules": [
            { "field": "header", "name": "x-plan", "op": "equals", "value": "paid" },
            { "field": "format", "op": "not_in", "value": ["openai_embeddings"] },
            { "field": "feature", "op": "used", "value": "images" },
            { "field": "input_tokens", "op": "at_least", "value": 100000 },
            { "field": "key", "op": "in", "value": [ApiKeyId::from_uuid(Uuid::from_u128(5)).to_string()] },
            { "field": "member", "op": "not_in", "value": [UserId::from_uuid(Uuid::from_u128(6)).to_string()] },
            { "field": "service_account", "op": "in", "value": [ServiceAccountId::from_uuid(Uuid::from_u128(8)).to_string()] },
            { "field": "header", "name": "x-beta", "op": "present", "value": null }
        ],
        "then": {
            "type": "model", "model": m(1),
            "fallback": { "type": "model", "model": m(2), "fallback": null, "fall_back_on": ["unavailable"], "timeout_seconds": 20, "retries": 2 },
            "fall_back_on": ["unavailable", "limited", "unsupported", "rejected"],
            "timeout_seconds": 10
        },
        "else": {
            "type": "split", "by": "caller",
            "branches": [
                { "weight": 90, "step": { "type": "model", "model": m(3), "fallback": null, "fall_back_on": ["unavailable", "limited", "unsupported"], "timeout_seconds": null } },
                { "weight": 10, "step": { "type": "model", "model": m(4), "fallback": null, "fall_back_on": ["unavailable", "limited", "unsupported"], "timeout_seconds": null } }
            ]
        }
    });
    let step = route(value.clone());
    assert_eq!(serde_json::to_value(&step).unwrap(), value);
    assert_eq!(step.validate(&|_| Known::Model), Ok(()));
    assert_eq!(step.models(), BTreeSet::from([id(1), id(2), id(3), id(4)]));
    assert!(step.uses(id(4)) && !step.uses(id(9)));
    assert_eq!(step.models_in_order(), [id(1), id(2), id(3), id(4)]);
    assert_eq!(step.primary(), Some(id(1)));
}

#[test]
fn validation_names_the_field_that_is_wrong() {
    let known = |m: CatalogueModelId| {
        if m == id(9) {
            Known::Missing
        } else {
            Known::Model
        }
    };
    let cases = [
        (json!({ "type": "model", "model": m(9) }), "route.model"),
        (
            json!({ "type": "model", "model": m(1), "timeout_seconds": 0 }),
            "route.timeout_seconds",
        ),
        (
            json!({ "type": "model", "model": m(1), "timeout_seconds": 3601 }),
            "route.timeout_seconds",
        ),
        (
            json!({ "type": "model", "model": m(1), "retries": 4 }),
            "route.retries",
        ),
        (
            json!({ "type": "model", "model": m(1), "fall_back_on": [], "fallback": { "type": "model", "model": m(2) } }),
            "route.fall_back_on",
        ),
        (
            json!({ "type": "model", "model": m(1), "fallback": { "type": "model", "model": m(9) } }),
            "route.fallback.model",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "header", "name": "X-Plan", "op": "equals", "value": "paid" }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.name",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "header", "name": "authorization", "op": "contains", "value": "sk-" }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.name",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "header", "name": "x-plan", "op": "equals" }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.value",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "header", "name": "x-plan", "op": "present", "value": "x" }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.value",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "header", "name": "x-plan", "op": "equals", "value": "a".repeat(201) }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.value",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "format", "op": "in", "value": ["openai_chat", "openai_chat"] }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.value",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "input_tokens", "op": "below", "value": 0 }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.value",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "key", "op": "in", "value": [] }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(2) } }),
            "route.rules.0.value",
        ),
        (
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "feature", "op": "used", "value": "tools" }], "then": { "type": "model", "model": m(1) }, "else": { "type": "model", "model": m(9) } }),
            "route.else.model",
        ),
        (
            json!({ "type": "split", "by": "request", "branches": [{ "weight": 99, "step": { "type": "model", "model": m(1) } }] }),
            "route.branches",
        ),
        (
            json!({ "type": "split", "by": "request", "branches": [{ "weight": 50, "step": { "type": "model", "model": m(1) } }, { "weight": 40, "step": { "type": "model", "model": m(2) } }] }),
            "route.branches",
        ),
        (
            json!({ "type": "split", "by": "request", "branches": [{ "weight": 100, "step": { "type": "model", "model": m(1) } }, { "weight": 0, "step": { "type": "model", "model": m(2) } }] }),
            "route.branches.0.weight",
        ),
        (
            json!({ "type": "split", "by": "request", "branches": [{ "weight": 50, "step": { "type": "model", "model": m(1) } }, { "weight": 50, "step": { "type": "model", "model": m(9) } }] }),
            "route.branches.1.step.model",
        ),
    ];
    for (value, param) in cases {
        let err = route(value.clone()).validate(&known).unwrap_err();
        assert_eq!(err.param, param, "{value}");
        assert!(
            err.message.ends_with('.') && err.message.len() <= 90,
            "{}",
            err.message
        );
    }
}

#[test]
fn a_route_names_the_problem_of_each_step_in_order() {
    let known = |id_: CatalogueModelId| {
        if id_ == id(9) {
            Known::Missing
        } else {
            Known::Model
        }
    };
    let step = route(json!({
        "type": "split", "by": "header",
        "branches": [
            { "weight": 50, "step": { "type": "model", "model": m(9), "retries": 4 } },
            { "weight": 50, "step": {
                "type": "model", "model": m(1), "timeout_seconds": 0,
                "fallback": { "type": "model", "model": m(9) }
            } }
        ]
    }));
    let found: Vec<String> = step.problems(&known).into_iter().map(|p| p.param).collect();
    assert_eq!(
        found,
        [
            "route.header",
            "route.branches.0.step.model",
            "route.branches.1.step.timeout_seconds",
            "route.branches.1.step.fallback.model",
        ]
    );
    assert_eq!(step.validate(&known).unwrap_err().param, "route.header");
    let flat = Step::Best(BestStep {
        by: BestBy::Cost,
        branches: (0..8)
            .map(|_| BestBranch {
                step: best("cost", &[1, 2, 3, 4, 5, 6, 7, 8]),
            })
            .collect(),
        fallback: None,
        fall_back_on: default_fall_back_on(),
    });
    let found = flat.problems(&known);
    assert_eq!(found.len(), 1, "the size is said once: {found:?}");
}

#[test]
fn a_route_is_capped_in_size_and_depth() {
    let mut chain = Step::model(id(1));
    for _ in 0..11 {
        chain = Step::Model(ModelStep {
            fallback: Some(Box::new(chain)),
            ..match Step::model(id(1)) {
                Step::Model(m) => m,
                _ => unreachable!(),
            }
        });
    }
    assert_eq!(chain.validate(&|_| Known::Model), Ok(()));
    let deeper = Step::Model(ModelStep {
        fallback: Some(Box::new(chain)),
        ..match Step::model(id(1)) {
            Step::Model(m) => m,
            _ => unreachable!(),
        }
    });
    let err = deeper.validate(&|_| Known::Model).unwrap_err();
    assert_eq!(err.message, "A route is at most 12 steps deep.");
    let wide = Step::Split(SplitStep {
        by: SplitBy::Request,
        header: None,
        branches: (0..4)
            .map(|_| Branch {
                weight: 25,
                step: Step::Split(SplitStep {
                    by: SplitBy::Request,
                    header: None,
                    branches: (0..8)
                        .map(|i| Branch {
                            weight: if i == 0 { 30 } else { 10 },
                            step: Step::model(id(1)),
                        })
                        .collect(),
                }),
            })
            .collect(),
    });
    let err = wide.validate(&|_| Known::Model).unwrap_err();
    assert_eq!(err.message, "A route has at most 32 steps.");
}

#[test]
fn a_fallback_chain_plans_every_step_in_order() {
    let step = route(json!({
        "type": "model", "model": m(1),
        "fallback": { "type": "model", "model": m(2), "fallback": { "type": "model", "model": m(3) } }
    }));
    assert_eq!(
        planned(&step, &World::new()),
        [
            (id(1), "route".to_owned()),
            (id(2), "route.fallback".to_owned()),
            (id(3), "route.fallback.fallback".to_owned())
        ]
    );
}

#[test]
fn conditions_branch_on_headers_formats_features_tokens_and_callers() {
    let with = |rule: serde_json::Value| {
        route(json!({
            "type": "condition", "match": "all", "rules": [rule],
            "then": { "type": "model", "model": m(1) },
            "else": { "type": "model", "model": m(2) }
        }))
    };
    let took = |step: &Step, w: &World| planned(step, w)[0].0;
    let mut w = World::new();
    let paid =
        with(json!({ "field": "header", "name": "x-plan", "op": "equals", "value": "paid" }));
    assert_eq!(took(&paid, &w), id(2));
    w.headers.push("X-Plan", "paid");
    assert_eq!(took(&paid, &w), id(1));
    let not_paid =
        with(json!({ "field": "header", "name": "x-plan", "op": "not_equals", "value": "paid" }));
    assert_eq!(took(&not_paid, &w), id(2));
    let contains =
        with(json!({ "field": "header", "name": "x-plan", "op": "contains", "value": "ai" }));
    assert_eq!(took(&contains, &w), id(1));
    let present = with(json!({ "field": "header", "name": "x-plan", "op": "present" }));
    let absent = with(json!({ "field": "header", "name": "x-team", "op": "absent" }));
    assert_eq!((took(&present, &w), took(&absent, &w)), (id(1), id(1)));

    let anthropic = with(json!({ "field": "format", "op": "in", "value": ["anthropic_messages"] }));
    assert_eq!(took(&anthropic, &w), id(2));
    w.format = AppFormat::AnthropicMessages;
    assert_eq!(took(&anthropic, &w), id(1));
    let gemini =
        with(json!({ "field": "format", "op": "in", "value": ["gemini", "gemini_embeddings"] }));
    assert_eq!(took(&gemini, &w), id(2));
    w.format = AppFormat::of(kaeso_kpp::DialectId::Gemini).unwrap();
    assert_eq!(took(&gemini, &w), id(1));
    assert_eq!(
        AppFormat::of(kaeso_kpp::DialectId::GeminiEmbeddings),
        Some(AppFormat::GeminiEmbeddings)
    );
    let decisions = with(json!({ "field": "format", "op": "in",
        "value": ["openai_decisions", "system_one", "gemini_decisions"] }));
    assert_eq!(took(&decisions, &w), id(2));
    for d in [
        kaeso_kpp::DialectId::OpenAiDecisions,
        kaeso_kpp::DialectId::SystemOne,
        kaeso_kpp::DialectId::GeminiDecisions,
    ] {
        w.format = AppFormat::of(d).unwrap();
        assert_eq!(took(&decisions, &w), id(1), "{d}");
    }
    let rerank = with(json!({ "field": "format", "op": "in", "value": ["cohere_rerank"] }));
    assert_eq!(took(&rerank, &w), id(2));
    w.format = AppFormat::of(kaeso_kpp::DialectId::CohereRerank).unwrap();
    assert_eq!(took(&rerank, &w), id(1));
    w.format = AppFormat::AnthropicMessages;

    let images = with(json!({ "field": "feature", "op": "used", "value": "images" }));
    let no_tools = with(json!({ "field": "feature", "op": "not_used", "value": "tools" }));
    assert_eq!((took(&images, &w), took(&no_tools, &w)), (id(2), id(1)));
    w.uses.insert(Feature::Images);
    assert_eq!(took(&images, &w), id(1));

    let long = with(json!({ "field": "input_tokens", "op": "at_least", "value": 100000 }));
    let short = with(json!({ "field": "input_tokens", "op": "below", "value": 100000 }));
    assert_eq!((took(&long, &w), took(&short, &w)), (id(2), id(1)));
    w.input_tokens = 100_000;
    assert_eq!((took(&long, &w), took(&short, &w)), (id(1), id(2)));

    let key = ApiKeyId::from_uuid(Uuid::from_u128(5));
    let keyed = with(json!({ "field": "key", "op": "in", "value": [key.to_string()] }));
    let others = with(json!({ "field": "key", "op": "not_in", "value": [key.to_string()] }));
    assert_eq!((took(&keyed, &w), took(&others, &w)), (id(2), id(1)));
    w.key = Some(key);
    assert_eq!((took(&keyed, &w), took(&others, &w)), (id(1), id(2)));
}

#[test]
fn any_needs_one_rule_and_all_needs_every_rule() {
    let both = |matches: &str| {
        route(json!({
            "type": "condition", "match": matches,
            "rules": [
                { "field": "header", "name": "x-plan", "op": "equals", "value": "paid" },
                { "field": "feature", "op": "used", "value": "tools" }
            ],
            "then": { "type": "model", "model": m(1) },
            "else": { "type": "model", "model": m(2) }
        }))
    };
    let mut w = World::new();
    w.headers.push("x-plan", "paid");
    assert_eq!(planned(&both("all"), &w)[0].0, id(2));
    assert_eq!(planned(&both("any"), &w)[0].0, id(1));
}

#[test]
fn a_split_follows_its_weights_and_keeps_a_caller_on_one_branch() {
    let split = |by: &str| {
        route(json!({
            "type": "split", "by": by,
            "branches": [
                { "weight": 80, "step": { "type": "model", "model": m(1) } },
                { "weight": 20, "step": { "type": "model", "model": m(2) } }
            ]
        }))
    };
    let per_request = split("request");
    let mut w = World::new();
    let mut second = 0;
    for n in 0..10_000u128 {
        w.request = Uuid::from_u128(n);
        if planned(&per_request, &w)[0].0 == id(2) {
            second += 1;
        }
    }
    assert!((1_700..2_300).contains(&second), "{second}");

    let per_caller = split("caller");
    w.caller = Some(Uuid::from_u128(77));
    let first = planned(&per_caller, &w)[0].clone();
    for n in 0..200u128 {
        w.request = Uuid::from_u128(n);
        assert_eq!(planned(&per_caller, &w)[0], first);
    }
    assert!(first.1.starts_with("route.branches."));
    w.caller = None;
    let mut seen = BTreeSet::new();
    for n in 0..200u128 {
        w.request = Uuid::from_u128(n);
        seen.insert(planned(&per_caller, &w)[0].0);
    }
    assert_eq!(
        seen.len(),
        2,
        "without a caller, a caller split draws per request"
    );
}

#[test]
fn a_split_by_header_keeps_each_value_on_one_branch() {
    let step = route(json!({
        "type": "split", "by": "header", "header": "x-user-id",
        "branches": [
            { "weight": 50, "step": { "type": "model", "model": m(1) } },
            { "weight": 50, "step": { "type": "model", "model": m(2) } }
        ]
    }));
    assert_eq!(step.validate(&|_| Known::Model), Ok(()));
    assert_eq!(
        serde_json::to_value(&step).unwrap()["header"],
        json!("x-user-id")
    );
    let mut w = World::new();
    let mut seen = BTreeSet::new();
    for user in 0..200u32 {
        w.headers = HeaderList::new().with("X-User-Id", format!("user-{user}"));
        let first = planned(&step, &w)[0].clone();
        for n in 0..20u128 {
            w.request = Uuid::from_u128(n);
            assert_eq!(planned(&step, &w)[0], first, "user-{user}");
        }
        seen.insert(first.0);
    }
    assert_eq!(seen.len(), 2, "different values land on both branches");

    w.headers = HeaderList::new();
    let mut drawn = BTreeSet::new();
    for n in 0..200u128 {
        w.request = Uuid::from_u128(n);
        drawn.insert(planned(&step, &w)[0].0);
    }
    assert_eq!(
        drawn.len(),
        2,
        "without the header, requests are drawn anew"
    );
}

#[test]
fn only_a_split_by_header_names_a_header_and_never_a_secret_one() {
    let split = |by: &str, header: serde_json::Value| {
        route(json!({
            "type": "split", "by": by, "header": header,
            "branches": [
                { "weight": 50, "step": { "type": "model", "model": m(1) } },
                { "weight": 50, "step": { "type": "model", "model": m(2) } }
            ]
        }))
    };
    let refused = |step: Step| {
        let e = step.validate(&|_| Known::Model).unwrap_err();
        (e.param, e.message)
    };
    assert_eq!(
        refused(split("header", json!(null))),
        (
            "route.header".to_owned(),
            "Name the header this split reads.".to_owned()
        )
    );
    assert_eq!(
        refused(split("caller", json!("x-user-id"))),
        (
            "route.header".to_owned(),
            "Only a split by header reads a header; remove `header`.".to_owned()
        )
    );
    assert_eq!(
        refused(split("header", json!("Authorization"))).1,
        "A header name is a lowercase HTTP token of up to 100 characters."
    );
    assert_eq!(
        refused(split("header", json!("cookie"))).1,
        "Routes can't read this header, since it carries credentials."
    );
    assert!(
        serde_json::to_value(split("request", json!(null)))
            .unwrap()
            .get("header")
            .is_none()
    );
}

#[test]
fn a_trace_names_every_decision_on_the_way_to_each_model() {
    let step = route(json!({
        "type": "condition", "match": "any",
        "rules": [
            { "field": "header", "name": "x-plan", "op": "equals", "value": "enterprise" },
            { "field": "input_tokens", "op": "at_least", "value": 100000 }
        ],
        "then": { "type": "model", "model": m(1), "fallback": { "type": "model", "model": m(2) } },
        "else": {
            "type": "split", "by": "request",
            "branches": [
                { "weight": 60, "step": { "type": "model", "model": m(3) } },
                { "weight": 40, "step": { "type": "model", "model": m(4) } }
            ]
        }
    }));
    let mut w = World::new();
    w.headers = HeaderList::new().with("x-plan", "enterprise");
    let traced = step.trace(&w.facts());
    assert!(matches!(
        traced.as_slice(),
        [
            Traced::Condition { path, rules, holds: true },
            Traced::Model { path: first, .. },
            Traced::Model { path: second, .. },
        ] if path == "route" && rules == &[true, false] && first == "route.then" && second == "route.then.fallback"
    ));

    w.headers = HeaderList::new();
    for n in 0..50u128 {
        w.request = Uuid::from_u128(n);
        let traced = step.trace(&w.facts());
        let [
            Traced::Condition {
                holds: false,
                rules,
                ..
            },
            Traced::Split {
                path,
                branch,
                weight,
                draw,
            },
            Traced::Model {
                path: model,
                step: chosen,
                ..
            },
        ] = traced.as_slice()
        else {
            panic!("{traced:?}");
        };
        assert_eq!(rules, &[false, false]);
        assert_eq!(path, "route.else");
        assert!(*draw < 100);
        assert_eq!(*branch, usize::from(*draw >= 60));
        assert_eq!(*weight, if *branch == 0 { 60 } else { 40 });
        assert_eq!(model, &format!("route.else.branches.{branch}.step"));
        assert_eq!(chosen.model, if *branch == 0 { id(3) } else { id(4) });
        assert_eq!(planned(&step, &w), [(chosen.model, model.clone())]);
    }
}

#[test]
fn a_split_turns_a_draw_into_a_branch_by_its_weights() {
    let Step::Split(split) = route(json!({
        "type": "split", "by": "request",
        "branches": [
            { "weight": 10, "step": { "type": "model", "model": m(1) } },
            { "weight": 30, "step": { "type": "model", "model": m(2) } },
            { "weight": 60, "step": { "type": "model", "model": m(3) } }
        ]
    })) else {
        unreachable!()
    };
    let branches: Vec<usize> = [0, 9, 10, 39, 40, 99]
        .into_iter()
        .map(|d| split.branch_for(d))
        .collect();
    assert_eq!(branches, [0, 0, 1, 1, 2, 2]);
}

#[test]
fn a_fallback_can_branch_too() {
    let step = route(json!({
        "type": "model", "model": m(1),
        "fallback": {
            "type": "condition", "match": "all",
            "rules": [{ "field": "feature", "op": "used", "value": "images" }],
            "then": { "type": "model", "model": m(2) },
            "else": { "type": "model", "model": m(3), "fallback": { "type": "model", "model": m(4) } }
        }
    }));
    let mut w = World::new();
    assert_eq!(
        planned(&step, &w).iter().map(|p| p.0).collect::<Vec<_>>(),
        [id(1), id(3), id(4)]
    );
    w.uses.insert(Feature::Images);
    assert_eq!(
        planned(&step, &w),
        [
            (id(1), "route".to_owned()),
            (id(2), "route.fallback.then".to_owned())
        ]
    );
}

#[test]
fn header_names_follow_http_tokens() {
    for good in ["x-plan", "x_team.1", "kaeso-route"] {
        assert!(valid_header_name(good), "{good}");
    }
    for bad in ["", "X-Plan", "x plan", "x:plan", &"x".repeat(101)] {
        assert!(!valid_header_name(bad), "{bad}");
    }
}

#[test]
fn features_come_from_what_the_request_uses() {
    use kaeso_kpp::{
        Block, FunctionTool, GenerateRequest, Message, Request, Role, Source, ToolDef,
    };
    let user = |blocks| GenerateRequest::new("fast").with_message(Message::new(Role::User, blocks));
    let plain = Request::Generate(user(vec![Block::text("hi")]));
    assert!(features_of(&plain).is_empty());
    let image = Request::Generate(
        user(vec![Block::image(
            Source::base64("image/png", "AAAA").unwrap(),
        )])
        .with_tool(ToolDef::Function(FunctionTool::new("f", None))),
    );
    assert_eq!(
        features_of(&image),
        BTreeSet::from([Feature::Images, Feature::Tools])
    );
    let counted = Request::CountTokens(user(vec![Block::image(
        Source::base64("image/png", "AAAA").unwrap(),
    )]));
    assert_eq!(features_of(&counted), BTreeSet::from([Feature::Images]));
}

#[test]
fn tools_a_conversation_brings_along_are_a_feature_while_the_model_is_offered_them() {
    let of = |tools: Option<serde_json::Value>, instructions: Option<&str>| {
        let mut body = serde_json::json!({
            "model": "fast",
            "input": [
                { "type": "additional_tools", "role": "developer", "tools": [
                    { "type": "namespace", "name": "functions", "description": "", "tools": [{ "type": "custom", "name": "exec" }] },
                ] },
                { "role": "user", "content": "Hi" },
            ],
        });
        if let Some(tools) = tools {
            body["tools"] = tools;
        }
        if let Some(instructions) = instructions {
            body["instructions"] = instructions.into();
        }
        let request = kaeso_codecs::dispatch::decode_request(
            kaeso_kpp::DialectId::OpenAiResponses,
            kaeso_kpp::RequestKind::Generate,
            &serde_json::to_vec(&body).unwrap(),
            &kaeso_codecs::HeaderList::new(),
        )
        .unwrap();
        features_of(&request)
    };
    let none = || Some(serde_json::json!([]));
    assert_eq!(of(None, None), BTreeSet::from([Feature::Tools]));
    assert_eq!(of(none(), None), BTreeSet::from([Feature::Tools]));
    assert!(
        of(none(), Some("You are a coding agent.")).is_empty(),
        "the former model's tools"
    );
}

#[test]
fn every_step_that_calls_a_model_is_found_and_pointed_at_another() {
    let mut step = route(json!({
        "type": "split", "by": "request", "branches": [
            { "weight": 50, "step": { "type": "model", "model": m(1), "fallback": { "type": "model", "model": m(2), "fallback": { "type": "model", "model": m(1) } } } },
            { "weight": 50, "step": { "type": "condition", "match": "any",
                "rules": [{ "field": "format", "op": "in", "value": ["openai_chat"] }],
                "then": { "type": "model", "model": m(3) }, "else": { "type": "model", "model": m(1) } } }
        ]
    }));
    assert_eq!(
        step.paths_of(id(1)),
        [
            "route.branches.0.step",
            "route.branches.0.step.fallback.fallback",
            "route.branches.1.step.else"
        ]
    );
    assert_eq!(step.paths_of(id(3)), ["route.branches.1.step.then"]);
    assert!(step.paths_of(id(9)).is_empty());
    assert_eq!(step.replace(id(1), id(4)), 3);
    assert!(!step.uses(id(1)) && step.uses(id(4)) && step.uses(id(2)));
    assert_eq!(step.replace(id(1), id(4)), 0);
}

fn best(by: &str, models: &[u128]) -> Step {
    let branches: Vec<_> = models
        .iter()
        .map(|n| json!({ "step": { "type": "model", "model": m(*n) } }))
        .collect();
    route(json!({ "type": "best", "by": by, "branches": branches }))
}

fn measured(value: u64, samples: u32) -> Option<Sampled> {
    Some(Sampled { value, samples })
}

fn first(step: &Step, w: &World) -> CatalogueModelId {
    planned(step, w).first().unwrap().0
}

fn models(step: &Step, w: &World) -> Vec<CatalogueModelId> {
    planned(step, w).into_iter().map(|p| p.0).collect()
}

#[test]
fn a_best_step_reads_with_its_defaults_and_refuses_what_it_cannot_take() {
    let step = best("cost", &[1, 2]);
    let Step::Best(b) = &step else {
        panic!("not a best step")
    };
    assert_eq!(b.by, BestBy::Cost);
    assert_eq!(b.fall_back_on, default_fall_back_on());
    assert_eq!(b.fallback, None);
    assert_eq!(route(serde_json::to_value(&step).unwrap()), step);
    assert!(step.validate(&|_| Known::Model).is_ok());
    for by in ["latency", "throughput", "cost", "least_busy"] {
        assert!(best(by, &[1, 2]).validate(&|_| Known::Model).is_ok());
    }
    assert!(
        serde_json::from_value::<Step>(json!({ "type": "best", "by": "price", "branches": [] }))
            .is_err()
    );

    let refused = |step: Step| {
        step.validate(&|id_| {
            if id_ == id(9) {
                Known::Missing
            } else {
                Known::Model
            }
        })
        .unwrap_err()
    };
    let e = refused(best("cost", &[1]));
    assert_eq!(
        (e.param.as_str(), e.message.as_str()),
        ("route.branches", "A `best` step has 2 to 8 branches.")
    );
    assert_eq!(
        refused(best("cost", &[1, 2, 3, 4, 5, 6, 7, 8, 10])).param,
        "route.branches"
    );
    assert!(
        best("cost", &[1, 2, 3, 4, 5, 6, 7, 8])
            .validate(&|_| Known::Model)
            .is_ok()
    );
    assert_eq!(
        refused(best("cost", &[1, 9])).param,
        "route.branches.1.step.model"
    );
    let e = refused(route(json!({
        "type": "best", "by": "cost", "fall_back_on": [],
        "branches": [
            { "step": { "type": "model", "model": m(1) } },
            { "step": { "type": "model", "model": m(2) } },
        ],
    })));
    assert_eq!(
        (e.param.as_str(), e.message.as_str()),
        (
            "route.fall_back_on",
            "Choose when this step moves on to its next branch."
        )
    );
    let e = refused(route(json!({
        "type": "best", "by": "cost",
        "branches": [
            { "step": { "type": "model", "model": m(1) } },
            { "step": { "type": "model", "model": m(2) } },
        ],
        "fallback": { "type": "model", "model": m(9) },
    })));
    assert_eq!(e.param, "route.fallback.model");
}

#[test]
fn a_best_step_counts_towards_a_routes_size_and_depth() {
    let mut deep = json!({ "type": "model", "model": m(1) });
    for _ in 0..MAX_DEPTH {
        deep = json!({ "type": "best", "by": "cost", "branches": [
            { "step": deep },
            { "step": { "type": "model", "model": m(2) } },
        ]});
    }
    let e = route(deep).validate(&|_| Known::Model).unwrap_err();
    assert_eq!(e.message, "A route is at most 12 steps deep.");

    let eight = |n: u128| json!({ "step": best("cost", &[n, n + 1, n + 2, n + 3, n + 4, n + 5, n + 6, n + 7]) });
    let wide = json!({ "type": "best", "by": "cost", "branches": [
        eight(1), eight(10), eight(20), eight(30),
    ]});
    let e = route(wide).validate(&|_| Known::Model).unwrap_err();
    assert_eq!(e.message, "A route has at most 32 steps.");
}

#[test]
fn without_numbers_a_best_step_takes_its_branches_as_written() {
    let w = World::new();
    for by in ["latency", "throughput", "cost", "least_busy"] {
        assert_eq!(models(&best(by, &[1, 2, 3]), &w), [id(1), id(2), id(3)]);
    }
}

#[test]
fn cost_takes_the_cheapest_branch_and_leaves_unpriced_ones_for_last() {
    let mut w = World::new();
    w.scores.live = true;
    for (n, cost) in [(1, Some(900)), (2, None), (3, Some(200)), (4, Some(200))] {
        w.scores.models.insert(
            id(n),
            Numbers {
                cost,
                ..Numbers::default()
            },
        );
    }
    assert_eq!(
        models(&best("cost", &[1, 2, 3, 4]), &w),
        [id(3), id(4), id(1), id(2)]
    );
}

#[test]
fn latency_takes_the_lowest_and_throughput_the_highest_among_measured_branches() {
    let mut w = World::new();
    w.scores.live = true;
    for (n, latency, throughput) in [(1, 800, 40_000), (2, 300, 90_000), (3, 500, 20_000)] {
        w.scores.models.insert(
            id(n),
            Numbers {
                latency: measured(latency, MIN_SAMPLES),
                throughput: measured(throughput, MIN_SAMPLES),
                ..Numbers::default()
            },
        );
    }
    assert_eq!(
        models(&best("latency", &[1, 2, 3]), &w),
        [id(2), id(3), id(1)]
    );
    assert_eq!(
        models(&best("throughput", &[1, 2, 3]), &w),
        [id(2), id(1), id(3)]
    );
}

#[test]
fn least_busy_takes_the_branch_with_the_fewest_requests_in_flight() {
    let mut w = World::new();
    w.scores.live = true;
    for (n, in_flight) in [(1, 4), (2, 0), (3, 4)] {
        w.scores.models.insert(
            id(n),
            Numbers {
                in_flight: Some(in_flight),
                ..Numbers::default()
            },
        );
    }
    assert_eq!(
        models(&best("least_busy", &[1, 2, 3]), &w),
        [id(2), id(1), id(3)]
    );
}

#[test]
fn a_branch_with_too_few_samples_gets_a_small_share_of_requests() {
    let mut w = World::new();
    w.scores.live = true;
    w.scores.models.insert(
        id(1),
        Numbers {
            latency: measured(900, MIN_SAMPLES),
            ..Numbers::default()
        },
    );
    w.scores.models.insert(
        id(2),
        Numbers {
            latency: measured(100, MIN_SAMPLES - 1),
            ..Numbers::default()
        },
    );
    let step = best("latency", &[1, 2, 3]);
    let mut taken = [0u32; 4];
    for n in 0..10_000u128 {
        w.request = Uuid::from_u128(n);
        let Traced::Best { ranking, .. } = &step.trace(&w.facts())[0] else {
            panic!("not a best step")
        };
        assert_eq!(ranking.explored, ranking.order[0] != 0);
        taken[usize::try_from(first(&step, &w).uuid().as_u128()).unwrap()] += 1;
    }
    assert!((9300..=9700).contains(&taken[1]), "{taken:?}");
    assert!((150..=350).contains(&taken[2]), "{taken:?}");
    assert!((150..=350).contains(&taken[3]), "{taken:?}");

    w.scores.live = false;
    for n in 0..1_000u128 {
        w.request = Uuid::from_u128(n);
        assert_eq!(first(&step, &w), id(1));
    }

    w.scores.live = true;
    let priced = best("cost", &[1, 2]);
    for n in 0..1_000u128 {
        w.request = Uuid::from_u128(n);
        assert_eq!(first(&priced, &w), id(1));
    }
}

#[test]
fn a_best_step_moves_on_for_its_own_reasons_and_ends_with_its_fallback() {
    let step = route(json!({
        "type": "best", "by": "cost", "fall_back_on": ["rejected"],
        "branches": [
            { "step": { "type": "model", "model": m(1),
                "fallback": { "type": "model", "model": m(2) } } },
            { "step": { "type": "model", "model": m(3) } },
        ],
        "fallback": { "type": "model", "model": m(4) },
    }));
    let w = World::new();
    let plan = step.plan(&w.facts());
    let paths: Vec<&str> = plan.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "route.branches.0.step",
            "route.branches.0.step.fallback",
            "route.branches.1.step",
            "route.fallback",
        ]
    );
    let next = |at: usize, why: Failure| plan[at].next(why);
    assert_eq!(next(0, Failure::Unavailable), Some(1), "its own fallback");
    assert_eq!(
        next(0, Failure::Rejected),
        Some(2),
        "its fallback doesn't take it, the step does: the next branch"
    );
    assert_eq!(next(1, Failure::Rejected), Some(2));
    assert_eq!(next(1, Failure::Unavailable), None);
    assert_eq!(next(2, Failure::Rejected), Some(3));
    assert_eq!(next(2, Failure::Limited), None);
    assert!(plan[3].exits.is_empty());
    assert_eq!(plan[0].passed.len(), 1);
    assert_eq!(plan[0].passed[0].path, "route");
    assert!(plan[1..].iter().all(|p| p.passed.is_empty()));
    assert_eq!(step.primary(), Some(id(1)));
    assert_eq!(step.compares_by(), [BestBy::Cost]);
    assert_eq!(step.paths_of(id(3)), ["route.branches.1.step".to_owned()]);
    let mut moved = step.clone();
    assert_eq!(moved.replace(id(4), id(5)), 1);
    assert!(moved.uses(id(5)));
}

#[test]
fn a_failure_leaves_a_nested_best_step_for_the_next_branch_around_it() {
    let step = route(json!({
        "type": "best", "by": "cost", "fall_back_on": ["unavailable", "rejected"],
        "branches": [
            { "step": {
                "type": "best", "by": "cost", "fall_back_on": ["unavailable"],
                "branches": [
                    { "step": { "type": "model", "model": m(1) } },
                    { "step": { "type": "model", "model": m(2) } },
                ],
            } },
            { "step": {
                "type": "best", "by": "latency",
                "branches": [
                    { "step": { "type": "model", "model": m(3) } },
                    { "step": { "type": "model", "model": m(4) } },
                ],
            } },
        ],
    }));
    let mut w = World::new();
    w.scores.live = true;
    for (n, cost) in [(1, 50), (2, 10), (3, 5), (4, 1)] {
        w.scores.models.insert(
            id(n),
            Numbers {
                cost: Some(cost),
                ..Numbers::default()
            },
        );
    }
    let plan = step.plan(&w.facts());
    let models: Vec<CatalogueModelId> = plan.iter().map(|p| p.step.model).collect();
    assert_eq!(
        models,
        [id(3), id(4), id(2), id(1)],
        "the outer step ranks each branch by the model it reaches first"
    );
    let passed: Vec<Vec<&str>> = plan
        .iter()
        .map(|p| p.passed.iter().map(|r| r.path.as_str()).collect())
        .collect();
    assert_eq!(
        passed,
        [
            vec!["route", "route.branches.1.step"],
            vec![],
            vec!["route.branches.0.step"],
            vec![],
        ]
    );
    assert_eq!(plan[0].next(Failure::Unsupported), Some(1));
    assert_eq!(
        plan[0].next(Failure::Rejected),
        Some(2),
        "the inner step doesn't take it, the outer one does"
    );
    assert_eq!(plan[1].next(Failure::Rejected), Some(2));
    assert_eq!(plan[2].next(Failure::Unavailable), Some(3));
    assert_eq!(plan[2].next(Failure::Rejected), None, "no branch is left");
    assert_eq!(plan[3].next(Failure::Unavailable), None);

    let mut deep = json!({ "type": "model", "model": m(1) });
    for n in 2..13u128 {
        deep = json!({ "type": "best", "by": "cost", "branches": [
            { "step": deep },
            { "step": { "type": "model", "model": m(n) } },
        ]});
    }
    let deep = route(deep);
    assert!(deep.validate(&|_| Known::Model).is_ok());
    let mut w = World::new();
    for n in 1..13u128 {
        w.scores.models.insert(
            id(n),
            Numbers {
                cost: Some(u64::try_from(n).unwrap()),
                ..Numbers::default()
            },
        );
    }
    assert_eq!(first(&deep, &w), id(1));
    assert_eq!(deep.plan(&w.facts()).len(), 12);
}

#[test]
fn a_branch_the_caller_may_not_use_carries_no_number_and_goes_last() {
    let mut w = World::new();
    w.scores.live = true;
    for (n, latency) in [(1, 900), (2, 100), (3, 500)] {
        w.scores.models.insert(
            id(n),
            Numbers {
                latency: measured(latency, MIN_SAMPLES),
                cost: Some(latency),
                ..Numbers::default()
            },
        );
    }
    w.scores.unusable.insert(id(2));
    w.scores.models.insert(id(4), Numbers::default());
    let step = best("latency", &[1, 2, 3, 4]);
    for n in 0..2_000u128 {
        w.request = Uuid::from_u128(n);
        let Traced::Best { ranking, .. } = &step.trace(&w.facts())[0] else {
            panic!("not a best step")
        };
        assert_ne!(ranking.order[0], 1, "never explored");
        assert_eq!(ranking.order[3], 1);
        assert_eq!(
            (ranking.candidates[1].value, ranking.candidates[1].usable),
            (None, false)
        );
    }
    assert_eq!(models(&best("cost", &[1, 2, 3]), &w), [id(3), id(1), id(2)]);
}

#[test]
fn every_best_step_is_ranked_for_a_request_even_where_it_does_not_go() {
    let step = route(json!({
        "type": "condition", "match": "all",
        "rules": [{ "field": "header", "name": "x-plan", "op": "equals", "value": "paid" }],
        "then": {
            "type": "best", "by": "cost",
            "branches": [
                { "step": { "type": "model", "model": m(1) } },
                { "step": { "type": "model", "model": m(2) } },
            ],
        },
        "else": {
            "type": "model", "model": m(3),
            "fallback": {
                "type": "best", "by": "least_busy",
                "branches": [
                    { "step": { "type": "model", "model": m(4) } },
                    { "step": { "type": "model", "model": m(5) } },
                ],
            },
        },
    }));
    let mut w = World::new();
    w.scores.models.insert(
        id(2),
        Numbers {
            cost: Some(1),
            ..Numbers::default()
        },
    );
    w.scores.models.insert(
        id(1),
        Numbers {
            cost: Some(9),
            ..Numbers::default()
        },
    );
    let ranked = step.rankings(&w.facts());
    let seen: Vec<(&str, BestBy, Vec<usize>)> = ranked
        .iter()
        .map(|r| (r.path.as_str(), r.by, r.ranking.order.clone()))
        .collect();
    assert_eq!(
        seen,
        [
            ("route.then", BestBy::Cost, vec![1, 0]),
            ("route.else.fallback", BestBy::LeastBusy, vec![0, 1]),
        ]
    );
    let reached: Vec<String> = step
        .trace(&w.facts())
        .into_iter()
        .filter_map(|t| match t {
            Traced::Best { path, .. } => Some(path),
            _ => None,
        })
        .collect();
    assert_eq!(reached, ["route.else.fallback"]);
}

fn classify(model: u128, labels: &[(&str, u128)], otherwise: u128) -> serde_json::Value {
    json!({
        "type": "classify",
        "model": m(model),
        "branches": labels
            .iter()
            .map(|(label, to)| json!({
                "label": label,
                "description": format!("Requests that are {label}."),
                "step": { "type": "model", "model": m(*to) }
            }))
            .collect::<Vec<_>>(),
        "else": { "type": "model", "model": m(otherwise) }
    })
}

fn decides(model: CatalogueModelId) -> Known {
    match model.uuid().as_u128() {
        9 => Known::Missing,
        n if n >= 100 => Known::Decides,
        _ => Known::Model,
    }
}

#[test]
fn a_classify_step_reads_with_its_defaults_and_writes_them_back() {
    let step = route(classify(100, &[("simple", 1), ("complex", 2)], 3));
    let Step::Classify(c) = &step else {
        panic!("not a classify step: {step:?}");
    };
    assert_eq!(c.question, DEFAULT_QUESTION);
    assert_eq!(c.reads, Reads::LastMessage);
    assert!(!c.system);
    assert_eq!(c.max_input_tokens, 2_000);
    assert_eq!(c.timeout_ms, 1_500);
    let written = serde_json::to_value(&step).unwrap();
    assert_eq!(written["question"], DEFAULT_QUESTION);
    assert_eq!(written["reads"], "last_message");
    assert_eq!(written["system"], false);
    assert_eq!(written["max_input_tokens"], 2_000);
    assert_eq!(written["timeout_ms"], 1_500);
    assert!(written["branches"][0].get("min_probability").is_none());
    assert_eq!(route(written), step);
    assert_eq!(step.validate(&decides), Ok(()));
}

#[test]
fn a_classify_step_refuses_what_a_decision_model_cant_take() {
    let base = || classify(100, &[("simple", 1), ("complex", 2)], 3);
    let with = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut v = base();
        f(&mut v);
        v
    };
    let cases: Vec<(serde_json::Value, &str, &str)> = vec![
        (
            classify(9, &[("a", 1), ("b", 2)], 3),
            "route.model",
            "This model is not in the project's catalogue.",
        ),
        (
            classify(1, &[("a", 1), ("b", 2)], 3),
            "route.model",
            "This model answers no decision questions; choose a decision model.",
        ),
        (
            with(&|v| v["question"] = json!("  ")),
            "route.question",
            "Ask a question of up to 500 characters.",
        ),
        (
            with(&|v| v["question"] = json!("x".repeat(501))),
            "route.question",
            "Ask a question of up to 500 characters.",
        ),
        (
            with(&|v| v["question"] = json!("Which?\u{0007}")),
            "route.question",
            "Ask a question of up to 500 characters.",
        ),
        (
            classify(100, &[("only", 1)], 3),
            "route.branches",
            "A classify step has 2 to 8 labels.",
        ),
        (
            classify(
                100,
                &[
                    ("a", 1),
                    ("b", 1),
                    ("c", 1),
                    ("d", 1),
                    ("e", 1),
                    ("f", 1),
                    ("g", 1),
                    ("h", 1),
                    ("i", 1),
                ],
                3,
            ),
            "route.branches",
            "A classify step has 2 to 8 labels.",
        ),
        (
            classify(100, &[("Simple", 1), ("b", 2)], 3),
            "route.branches.0.label",
            "A label is up to 32 lowercase letters, digits, `-` and `_`, and not `else`.",
        ),
        (
            classify(100, &[("a", 1), ("else", 2)], 3),
            "route.branches.1.label",
            "A label is up to 32 lowercase letters, digits, `-` and `_`, and not `else`.",
        ),
        (
            classify(100, &[("a", 1), ("-a", 2)], 3),
            "route.branches.1.label",
            "A label is up to 32 lowercase letters, digits, `-` and `_`, and not `else`.",
        ),
        (
            classify(100, &[("a", 1), (&"x".repeat(33), 2)], 3),
            "route.branches.1.label",
            "A label is up to 32 lowercase letters, digits, `-` and `_`, and not `else`.",
        ),
        (
            classify(100, &[("a", 1), ("a", 2)], 3),
            "route.branches.1.label",
            "Give each label once.",
        ),
        (
            with(&|v| v["branches"][1]["description"] = json!("")),
            "route.branches.1.description",
            "Describe the label in up to 300 characters.",
        ),
        (
            with(&|v| v["branches"][0]["description"] = json!("y".repeat(301))),
            "route.branches.0.description",
            "Describe the label in up to 300 characters.",
        ),
        (
            with(&|v| v["branches"][0]["min_probability"] = json!(0)),
            "route.branches.0.min_probability",
            "A least probability is 1 to 99 percent.",
        ),
        (
            with(&|v| v["branches"][0]["min_probability"] = json!(100)),
            "route.branches.0.min_probability",
            "A least probability is 1 to 99 percent.",
        ),
        (
            with(&|v| v["max_input_tokens"] = json!(99)),
            "route.max_input_tokens",
            "A classify step reads 100 to 32,000 tokens.",
        ),
        (
            with(&|v| v["max_input_tokens"] = json!(32_001)),
            "route.max_input_tokens",
            "A classify step reads 100 to 32,000 tokens.",
        ),
        (
            with(&|v| v["timeout_ms"] = json!(99)),
            "route.timeout_ms",
            "A classify timeout is 100 to 10,000 milliseconds.",
        ),
        (
            with(&|v| v["timeout_ms"] = json!(10_001)),
            "route.timeout_ms",
            "A classify timeout is 100 to 10,000 milliseconds.",
        ),
        (
            with(&|v| v["else"] = json!({ "type": "model", "model": m(9) })),
            "route.else.model",
            "This model is not in the project's catalogue.",
        ),
    ];
    for (value, param, message) in cases {
        let err = route(value.clone()).validate(&decides).unwrap_err();
        assert_eq!(
            (err.param.as_str(), err.message.as_str()),
            (param, message),
            "{value}"
        );
        assert!(err.message.ends_with('.') && err.message.len() <= 90);
    }
    let fine = with(&|v| {
        v["question"] = json!("How hard is it?\nThink of the steps it takes.");
        v["branches"][0]["min_probability"] = json!(80);
        v["branches"][1]["label"] = json!("needs-code_2");
        v["max_input_tokens"] = json!(32_000);
        v["timeout_ms"] = json!(100);
    });
    assert_eq!(route(fine).validate(&decides), Ok(()));
}

#[test]
fn a_classify_step_comes_before_every_model() {
    let first = classify(100, &[("a", 1), ("b", 2)], 3);
    let after_model = json!({ "type": "model", "model": m(4), "fallback": first.clone() });
    let err = route(after_model).validate(&decides).unwrap_err();
    assert_eq!(err.param, "route.fallback");
    assert_eq!(
        err.message,
        "A classify step comes before every model, not in a fallback or `best` step."
    );
    let in_best = json!({
        "type": "best", "by": "latency",
        "branches": [{ "step": first.clone() }, { "step": { "type": "model", "model": m(4) } }]
    });
    assert_eq!(
        route(in_best).validate(&decides).unwrap_err().param,
        "route.branches.0.step"
    );
    let best_fallback = json!({
        "type": "best", "by": "cost",
        "branches": [{ "step": { "type": "model", "model": m(4) } }, { "step": { "type": "model", "model": m(5) } }],
        "fallback": first.clone()
    });
    assert_eq!(
        route(best_fallback).validate(&decides).unwrap_err().param,
        "route.fallback"
    );
    let under_condition = json!({
        "type": "condition", "match": "all",
        "rules": [{ "field": "header", "name": "x-tier", "op": "present" }],
        "then": first.clone(),
        "else": { "type": "split", "by": "request", "branches": [
            { "weight": 50, "step": first.clone() },
            { "weight": 50, "step": { "type": "model", "model": m(4) } }
        ] }
    });
    assert_eq!(route(under_condition).validate(&decides), Ok(()));
    let mut nested = classify(100, &[("a", 1), ("b", 2)], 3);
    nested["branches"][0]["step"] = classify(101, &[("c", 1), ("d", 2)], 3);
    assert_eq!(route(nested.clone()).validate(&decides), Ok(()));
    let mut three = nested.clone();
    three["branches"][0]["step"]["else"] = classify(102, &[("e", 1), ("f", 2)], 3);
    let err = route(three).validate(&decides).unwrap_err();
    assert_eq!(err.param, "route.branches.0.step.else");
    assert_eq!(
        err.message,
        "A request passes at most 2 classify steps; nest them less deeply."
    );
    let mut five = classify(100, &[("a", 1), ("b", 2)], 3);
    five["branches"][0]["step"] = classify(101, &[("c", 1), ("d", 2)], 3);
    five["branches"][1]["step"] = classify(102, &[("c", 1), ("d", 2)], 3);
    five["else"] = classify(103, &[("c", 1), ("d", 2)], 3);
    assert_eq!(route(five.clone()).validate(&decides), Ok(()));
    let split = json!({ "type": "split", "by": "request", "branches": [
        { "weight": 50, "step": five },
        { "weight": 50, "step": classify(104, &[("x", 1), ("y", 2)], 3) }
    ] });
    let err = route(split).validate(&decides).unwrap_err();
    assert_eq!(err.message, "A route has at most 4 classify steps.");
}

#[test]
fn a_label_takes_its_branch_and_no_label_takes_else() {
    let step = route(classify(100, &[("simple", 1), ("complex", 2)], 3));
    let mut w = World::new();
    assert_eq!(planned(&step, &w), vec![(id(3), "route.else".to_owned())]);
    w.labels.insert("route".to_owned(), Some(1));
    assert_eq!(
        planned(&step, &w),
        vec![(id(2), "route.branches.1.step".to_owned())]
    );
    w.labels.insert("route".to_owned(), None);
    assert_eq!(planned(&step, &w), vec![(id(3), "route.else".to_owned())]);
    w.labels.insert("route".to_owned(), Some(7));
    assert_eq!(planned(&step, &w), vec![(id(3), "route.else".to_owned())]);

    w.labels.insert("route".to_owned(), Some(0));
    assert_eq!(
        step.trace(&w.facts())[0],
        Traced::Classify {
            path: "route".to_owned(),
            branch: Some(0)
        }
    );
}

#[test]
fn a_labelled_request_keeps_its_branchs_fallbacks() {
    let mut value = classify(100, &[("simple", 1), ("complex", 2)], 3);
    value["branches"][0]["step"]["fallback"] = json!({ "type": "model", "model": m(4) });
    let step = route(value);
    let mut w = World::new();
    w.labels.insert("route".to_owned(), Some(0));
    let plan = step.plan(&w.facts());
    assert_eq!(
        plan.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(),
        ["route.branches.0.step", "route.branches.0.step.fallback"]
    );
    assert_eq!(plan[0].next(Failure::Unavailable), Some(1));
}

#[test]
fn pending_steps_follow_the_request_and_stop_at_each_unknown_label() {
    let mut nested = classify(100, &[("code", 1), ("chat", 2)], 3);
    nested["branches"][0]["step"] = classify(101, &[("easy", 4), ("hard", 5)], 6);
    let regulated = json!({
        "type": "condition", "match": "all",
        "rules": [{ "field": "header", "name": "x-data", "op": "equals", "value": "regulated" }],
        "then": classify(102, &[("easy", 7), ("hard", 8)], 8),
        "else": nested
    });
    let step = route(regulated);
    assert_eq!(step.validate(&decides), Ok(()));
    let mut w = World::new();
    let first: Vec<(String, CatalogueModelId, usize)> = step
        .pending(&w.facts())
        .into_iter()
        .map(|(path, p)| (path, p.step.model, p.depth))
        .collect();
    assert_eq!(first, vec![("route.else".to_owned(), id(100), 0)]);

    w.labels.insert("route.else".to_owned(), Some(0));
    let second: Vec<(String, CatalogueModelId, usize)> = step
        .pending(&w.facts())
        .into_iter()
        .map(|(path, p)| (path, p.step.model, p.depth))
        .collect();
    assert_eq!(
        second,
        vec![("route.else.branches.0.step".to_owned(), id(101), 1)]
    );
    w.labels.insert("route.else".to_owned(), Some(1));
    assert!(step.pending(&w.facts()).is_empty());
    w.labels.insert("route.else".to_owned(), None);
    assert!(step.pending(&w.facts()).is_empty());

    let mut regulated_world = World::new();
    regulated_world.headers.push("x-data", "regulated");
    let only: Vec<CatalogueModelId> = step
        .pending(&regulated_world.facts())
        .into_iter()
        .map(|(_, p)| p.step.model)
        .collect();
    assert_eq!(only, vec![id(102)]);
}

#[test]
fn a_minimum_probability_sends_unsure_labels_to_else() {
    let mut value = classify(100, &[("simple", 1), ("complex", 2)], 3);
    value["branches"][0]["min_probability"] = json!(80);
    let Step::Classify(c) = route(value) else {
        unreachable!()
    };
    assert_eq!(c.verdict(0, Some(0.8)), Ok(0));
    assert_eq!(c.verdict(0, Some(0.95)), Ok(0));
    assert_eq!(c.verdict(0, Some(0.799)), Err(Unclassified::Unsure));
    assert_eq!(c.verdict(0, None), Err(Unclassified::Unsure));
    assert_eq!(c.verdict(1, Some(0.51)), Ok(1));
    assert_eq!(c.verdict(1, None), Ok(1));
    assert_eq!(c.verdict(2, Some(1.0)), Err(Unclassified::Failed));
    assert_eq!(c.label(Some(0)), "simple");
    assert_eq!(c.label(None), ELSE_LABEL);
    assert_eq!(c.label(Some(5)), ELSE_LABEL);
}

#[test]
fn the_decision_model_counts_as_a_model_of_the_route() {
    let mut step = route(classify(100, &[("simple", 1), ("complex", 2)], 3));
    assert_eq!(
        step.models(),
        BTreeSet::from([id(100), id(1), id(2), id(3)])
    );
    assert_eq!(step.models_in_order(), vec![id(100), id(1), id(2), id(3)]);
    assert!(step.uses(id(100)));
    assert_eq!(step.classifiers(), BTreeSet::from([id(100)]));
    assert_eq!(step.paths_of(id(100)), vec!["route".to_owned()]);
    assert_eq!(
        step.paths_of(id(2)),
        vec!["route.branches.1.step".to_owned()]
    );
    assert_eq!(step.primary(), Some(id(3)));
    assert_eq!(step.replace(id(100), id(101)), 1);
    assert_eq!(step.classifiers(), BTreeSet::from([id(101)]));
    assert_eq!(step.replace(id(3), id(4)), 1);
    assert_eq!(step.primary(), Some(id(4)));
    assert_eq!(
        step.classify_steps()
            .into_iter()
            .map(|(path, c)| (path, c.model))
            .collect::<Vec<_>>(),
        vec![("route".to_owned(), id(101))]
    );
}

#[test]
fn a_best_step_under_a_label_ranks_the_branch_the_label_took() {
    let mut value = classify(100, &[("simple", 1), ("complex", 2)], 3);
    value["branches"][1]["step"] = json!({
        "type": "best", "by": "cost",
        "branches": [{ "step": { "type": "model", "model": m(5) } }, { "step": { "type": "model", "model": m(6) } }]
    });
    let step = route(value);
    let mut w = World::new();
    w.labels.insert("route".to_owned(), Some(1));
    w.scores.models.insert(
        id(5),
        Numbers {
            cost: Some(900),
            ..Numbers::default()
        },
    );
    w.scores.models.insert(
        id(6),
        Numbers {
            cost: Some(100),
            ..Numbers::default()
        },
    );
    let plan = step.plan(&w.facts());
    assert_eq!(plan[0].step.model, id(6));
    assert_eq!(plan[0].passed.len(), 1);
    assert_eq!(step.compares_by(), vec![BestBy::Cost]);
    assert_eq!(step.rankings(&w.facts()).len(), 1);
}

#[test]
fn labels_are_short_lowercase_words() {
    for good in ["simple", "a", "needs-code", "tier_2", "0", &"x".repeat(32)] {
        assert!(valid_label(good), "{good}");
    }
    for bad in [
        "",
        "else",
        "Simple",
        "-a",
        "_a",
        "a b",
        "ä",
        &"x".repeat(33),
    ] {
        assert!(!valid_label(bad), "{bad}");
    }
}

#[test]
fn an_effort_is_kept_for_a_later_step_only_where_the_route_leads_to_one_that_takes_it() {
    // Models 1 and 2 can't be asked for an effort yet, 3 and 4 answer without one, 5 takes it and
    // 9 isn't the caller's to use.
    let effort = |model: CatalogueModelId| {
        [
            (vec![1, 2], EffortAt::Unwritten),
            (vec![3, 4], EffortAt::LeftOut),
            (vec![5], EffortAt::Taken),
        ]
        .into_iter()
        .find_map(|(models, at)| models.iter().any(|n| id(*n) == model).then_some(at))
    };
    let chain = |models: &[u128], on: &[&str]| {
        let mut step = None;
        for n in models.iter().rev() {
            let mut model = json!({ "type": "model", "model": m(*n), "fall_back_on": on });
            if let Some(fallback) = step {
                model["fallback"] = fallback;
            }
            step = Some(model);
        }
        route(step.unwrap())
    };
    let kept = |step: &Step, at: usize| {
        let w = World::new();
        effort_taken_later(&step.plan(&w.facts()), at, effort)
    };
    let default = ["unavailable", "limited", "unsupported"];
    for (models, at, expected) in [
        (vec![1, 5], 0, true),
        (vec![1], 0, false),
        (vec![5, 1], 1, false),
        (vec![1, 2, 5], 0, true),
        (vec![1, 2, 5], 1, true),
        (vec![1, 2], 0, false),
        (vec![1, 3], 0, false),
        (vec![1, 3, 4, 5], 0, true),
        (vec![1, 9, 5], 0, true),
        (vec![1, 9], 0, false),
    ] {
        let step = chain(&models, &default);
        assert_eq!(kept(&step, at), expected, "{models:?} from {at}");
    }
    // Without that exit a step's own refusal would end the route.
    assert!(!kept(&chain(&[1, 5], &["unavailable"]), 0));
    let ends_at_the_second = route(json!({
        "type": "model", "model": m(1),
        "fallback": { "type": "model", "model": m(2), "fall_back_on": ["unavailable"],
            "fallback": { "type": "model", "model": m(5) } },
    }));
    assert!(!kept(&ends_at_the_second, 0));

    let best = route(json!({
        "type": "best", "by": "cost", "fall_back_on": ["unsupported"],
        "branches": [
            { "step": { "type": "model", "model": m(1), "fall_back_on": ["unavailable"],
                "fallback": { "type": "model", "model": m(5) } } },
            { "step": { "type": "model", "model": m(2) } },
        ],
        "fallback": { "type": "model", "model": m(3) },
    }));
    assert!(
        !kept(&best, 0),
        "a refusal passes the step's own fallback, which alone takes the effort"
    );
}
