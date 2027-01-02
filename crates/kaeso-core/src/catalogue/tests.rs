use std::collections::BTreeSet;
use std::sync::Arc;

use kaeso_kpp::{
    Block, DialectId, DocumentBlock, EmbedInput, EmbedRequest, FunctionTool, GenerateRequest,
    JsonSchemaSpec, Message, OutputSpec, RawJson, ReasoningConfig, ReasoningEffort, ReasoningMode,
    Request, Role, Source, ToolChoice, ToolDef,
};
use rust_decimal_macros::dec;
use uuid::Uuid;

use super::capability::{
    EffortAt, Sent, effort_at, effort_levels, fit_responses, fit_shared, model_info, prepare,
    prepare_shared, refuse_effort,
};
use super::resolve::{
    Access, AccessLevel, Alias, Catalogue, ResolveError, Resolved, UnreadableAlias, Via, spelling,
};
use super::route::Step;
use super::*;
use crate::id::CatalogueModelId;
use crate::provider;

fn snapshot() -> kpmr::Catalogue {
    kpmr::embedded().unwrap()
}

fn entry(provider: &str, model: &str) -> Entry {
    Entry {
        id: Uuid::now_v7(),
        provider: provider.into(),
        model_id: model.into(),
        overrides: Fields::default(),
        custom: false,
        delisted: false,
        last_known: None,
        availability: None,
        availability_checked_at: None,
        target: None,
        prices: None,
    }
}

fn eff(e: &Entry) -> Effective {
    effective(e, &snapshot(), &OrgProviders::default()).unwrap()
}

fn catalogue(providers: &str) -> Vec<u8> {
    format!(r#"{{"format":1,"provider_ids":[],"providers":{providers}}}"#).into_bytes()
}

fn feed(pricing: &str) -> Vec<u8> {
    catalogue(&format!(
        r#"{{"openai":{{"id":"openai","models":{{"gpt-4o":{{"id":"gpt-4o","pricing":{pricing},"limits":{{"context":1,"output":1}}}}}}}}}}"#
    ))
}

#[test]
fn a_price_of_zero_from_kpmr_is_free_and_a_spend_budget_admits_it() {
    let ids = crate::provider::known_ids();
    let parsed = kpmr::parse(
        &feed(r#"{"unit":"usd_per_million_tokens","input":"0","output":"0"}"#),
        &ids,
    )
    .unwrap();
    let e = entry("openai", "gpt-4o");
    let zeroed = effective(&e, &parsed.catalogue, &OrgProviders::default()).unwrap();
    assert_eq!(zeroed.fields.input_price, Some(dec!(0)));
    let admitted = crate::cost::unpriced_model(
        &zeroed.fields,
        &e.overrides,
        kaeso_kpp::RequestKind::Generate,
        "gpt-4o",
    );
    assert_eq!(admitted, None);
    let unknown = kpmr::parse(
        &feed(r#"{"unit":"usd_per_million_tokens","input":null,"output":"0"}"#),
        &ids,
    )
    .unwrap();
    let unknown = effective(&e, &unknown.catalogue, &OrgProviders::default()).unwrap();
    let refused = crate::cost::unpriced_model(
        &unknown.fields,
        &e.overrides,
        kaeso_kpp::RequestKind::Generate,
        "gpt-4o",
    );
    assert_eq!(refused.map(|u| u.feature), Some("gpt-4o".to_owned()));
    for bad in [
        r#"{"unit":"usd_per_million_tokens","input":"-1"}"#,
        r#"{"unit":"usd_per_million_tokens","input":"1000001"}"#,
        r#"{"unit":"usd_per_million_tokens","input":"x"}"#,
        r#"{"unit":"usd_per_million_tokens","input":0.5}"#,
    ] {
        let p = kpmr::parse(&feed(bad), &ids).unwrap();
        assert_eq!(p.skipped, ["openai/gpt-4o"], "{bad}");
    }
}

#[test]
fn every_anthropic_model_in_the_shipped_catalogue_says_whether_it_takes_adaptive_thinking() {
    let snap = snapshot();
    for (id, model) in &snap.providers["anthropic"].models {
        assert!(
            Fields::from_kpmr(model).adaptive_thinking.is_some(),
            "anthropic/{id} has no reasoning.adaptive_thinking"
        );
    }
    let haiku = Fields::from_kpmr(snap.model("anthropic", "claude-haiku-5-5").unwrap());
    assert_eq!(
        (haiku.adaptive_thinking, haiku.thinking_binding),
        (Some(true), Some(true))
    );
    let fable = Fields::from_kpmr(snap.model("anthropic", "claude-fable-5-1").unwrap());
    assert_eq!(fable.forced_tool_choice, Some(false));
    let mini = Fields::from_kpmr(snap.model("openai", "gpt-5.4-mini").unwrap());
    assert_eq!(mini.egress_dialect, Some(DialectId::OpenAiResponses));
    let cohere = Fields::from_kpmr(snap.model("cohere", "north-mini-code-1.0").unwrap());
    assert_eq!(
        cohere.efforts.as_deref(),
        Some(&["none".to_owned(), "high".to_owned()][..])
    );
}

#[test]
fn from_kpmr_keeps_the_effort_levels_this_gateway_knows_and_derives_the_dialect_of_embeddings() {
    let ids = crate::provider::known_ids();
    let feed = catalogue(
        r#"{"openai":{"id":"openai","models":{
        "a":{"id":"a","reasoning":{"efforts":["low","galactic"],"adaptive_thinking":null,"thinking_binding":null},"capabilities":{"forced_tool_choice":false}},
        "b":{"id":"b","kind":"embedding","gateway":{"egress_dialect":null}},
        "c":{"id":"c","kind":"embedding","gateway":{"egress_dialect":"openai_responses"}}
    }}}"#,
    );
    let parsed = kpmr::parse(&feed, &ids).unwrap();
    assert!(parsed.skipped.is_empty(), "{:?}", parsed.skipped);
    let fields = |id: &str| Fields::from_kpmr(parsed.catalogue.model("openai", id).unwrap());
    let a = fields("a");
    assert_eq!(a.efforts.as_deref(), Some(&["low".to_owned()][..]));
    assert_eq!(a.forced_tool_choice, Some(false));
    assert_eq!(a.egress_dialect, None);
    assert_eq!(
        fields("b").egress_dialect,
        Some(DialectId::OpenAiEmbeddings)
    );
    assert_eq!(
        fields("c").egress_dialect,
        Some(DialectId::OpenAiResponses),
        "KPMR's dialect wins over the one Kaeso derives"
    );
}

#[test]
fn kpmrs_reasoning_price_holds_until_a_price_is_set_by_hand() {
    let qwen = eff(&entry("alibaba", "qwen-plus"));
    assert_eq!(qwen.fields.reasoning_price, Some(dec!(4)));
    assert_eq!(qwen.fields.output_price, Some(dec!(1.2)));
    let kpmr = qwen.fields.clone();
    let negotiated = Fields {
        output_price: Some(dec!(1)),
        ..Fields::default()
    }
    .over_kpmr(kpmr.clone());
    assert_eq!(
        negotiated.reasoning_price, None,
        "the negotiated output price holds for reasoning"
    );
    let both = Fields {
        output_price: Some(dec!(1)),
        reasoning_price: Some(dec!(3)),
        ..Fields::default()
    }
    .over_kpmr(kpmr);
    assert_eq!(both.reasoning_price, Some(dec!(3)));
}

#[test]
fn overrides_win_over_kpmrs_values() {
    let mut e = entry("anthropic", "claude-haiku-4-5");
    let base = eff(&e);
    assert_eq!(base.fields.input_price, Some(dec!(1)));
    assert_eq!(base.fields.output_limit, Some(64_000));
    assert_eq!(base.fields.adaptive_thinking, Some(false));
    assert_eq!(base.fields.efforts.as_deref(), Some(&[][..]));
    assert_eq!(base.dialect, DialectId::AnthropicMessages);
    e.overrides.input_price = Some(dec!(0.8));
    e.overrides.adaptive_thinking = Some(true);
    let over = eff(&e);
    assert_eq!(over.fields.input_price, Some(dec!(0.8)));
    assert_eq!(over.fields.output_price, Some(dec!(5)));
    assert_eq!(over.fields.adaptive_thinking, Some(true));
    let opus = eff(&entry("anthropic", "claude-opus-4-6"));
    assert_eq!(
        opus.fields.efforts.unwrap(),
        ["low", "medium", "high", "max"]
    );
    assert_eq!(
        eff(&entry("openai", "text-embedding-3-small")).dialect,
        DialectId::OpenAiEmbeddings
    );
    assert_eq!(
        eff(&entry("openai", "gpt-4o")).dialect,
        DialectId::OpenAiResponses
    );
}

#[test]
fn the_one_hour_write_price_follows_an_override_then_an_overridden_input_price_then_kpmr() {
    let ids = crate::provider::known_ids();
    let feed = catalogue(
        r#"{"anthropic":{"id":"anthropic","models":{
        "listed":{"id":"listed","pricing":{"unit":"usd_per_million_tokens","input":"3","cache_write":"3.75","cache_write_1h":"6.5"}},
        "unlisted":{"id":"unlisted","pricing":{"unit":"usd_per_million_tokens","input":"3","cache_write":"3.75","cache_write_1h":null}}
    }}}"#,
    );
    let parsed = kpmr::parse(&feed, &ids).unwrap();
    let one_hour = |model: &str, overrides: Fields| {
        let mut e = entry("anthropic", model);
        e.overrides = overrides;
        let x = effective(&e, &parsed.catalogue, &OrgProviders::default()).unwrap();
        crate::cost::one_hour_cache_write_price(&x.fields)
    };
    assert_eq!(
        one_hour("listed", Fields::default()),
        Some(dec!(6.5)),
        "KPMR's price"
    );
    assert_eq!(
        one_hour(
            "listed",
            Fields {
                cache_write_1h_price: Some(dec!(9)),
                input_price: Some(dec!(1)),
                ..Fields::default()
            }
        ),
        Some(dec!(9)),
        "an override of the one-hour price wins"
    );
    assert_eq!(
        one_hour(
            "listed",
            Fields {
                input_price: Some(dec!(2)),
                ..Fields::default()
            }
        ),
        Some(dec!(4)),
        "an overridden input price keeps twice itself"
    );
    assert_eq!(
        one_hour("unlisted", Fields::default()),
        Some(dec!(6)),
        "twice the input price"
    );
    assert_eq!(one_hour("absent", Fields::default()), None);
}

fn tiered_feed() -> kpmr::Catalogue {
    let feed = catalogue(
        r#"{"openai":{"id":"openai","models":{
        "astra":{"id":"astra","pricing":{"unit":"usd_per_million_tokens","input":"10","output":"50","cache_read":"1","cache_write":"12.5",
            "tiers":[{"context_above":272000,"input":"20","output":"75","cache_read":"2","cache_write":"25"}]}}
    }}}"#,
    );
    kpmr::parse(&feed, &crate::provider::known_ids())
        .unwrap()
        .catalogue
}

fn astra_tier() -> PriceTier {
    PriceTier {
        context_above: 272_000,
        input_price: Some(dec!(20)),
        output_price: Some(dec!(75)),
        cache_read_price: Some(dec!(2)),
        cache_write_price: Some(dec!(25)),
        cache_write_1h_price: None,
    }
}

#[test]
fn kpmrs_long_context_prices_stay_until_an_override_sets_a_price_without_them() {
    let snap = tiered_feed();
    let tiers = |overrides: Fields| {
        let mut e = entry("openai", "astra");
        e.overrides = overrides;
        effective(&e, &snap, &OrgProviders::default())
            .unwrap()
            .fields
            .price_tiers
    };
    assert_eq!(tiers(Fields::default()), Some(vec![astra_tier()]));
    assert_eq!(
        tiers(Fields {
            display_name: Some("Astra".into()),
            context_limit: Some(400_000),
            ..Fields::default()
        }),
        Some(vec![astra_tier()]),
        "fields other than prices keep them"
    );
    for overrides in [
        Fields {
            input_price: Some(dec!(8)),
            ..Fields::default()
        },
        Fields {
            output_price: Some(dec!(40)),
            ..Fields::default()
        },
        Fields {
            cache_read_price: Some(dec!(0.5)),
            ..Fields::default()
        },
        Fields {
            cache_write_price: Some(dec!(10)),
            ..Fields::default()
        },
    ] {
        assert_eq!(tiers(overrides.clone()), None, "{overrides:?}");
    }
    let own = vec![PriceTier {
        context_above: 128_000,
        input_price: Some(dec!(9)),
        ..PriceTier::default()
    }];
    assert_eq!(
        tiers(Fields {
            input_price: Some(dec!(8)),
            price_tiers: Some(own.clone()),
            ..Fields::default()
        }),
        Some(own),
        "tiers set with the prices are kept"
    );
    assert_eq!(
        tiers(Fields {
            price_tiers: Some(Vec::new()),
            ..Fields::default()
        }),
        Some(Vec::new()),
        "an empty list turns KPMR's tiers off"
    );
    let one_hour = tiers(Fields {
        cache_write_1h_price: Some(dec!(30)),
        ..Fields::default()
    });
    assert_eq!(
        one_hour,
        Some(vec![PriceTier {
            cache_write_1h_price: Some(dec!(30)),
            ..astra_tier()
        }]),
        "a one-hour price set by hand holds for long prompts too"
    );
    assert_eq!(
        preview("openai", "astra", &snap).unwrap().price_tiers,
        Some(vec![astra_tier()])
    );
}

#[test]
fn a_custom_providers_model_has_only_the_tiers_set_by_hand() {
    let org = OrgProviders::new(vec![custom_provider("openai", DialectId::OpenAiChat)]);
    let mut e = entry("openai", "astra");
    e.custom = true;
    e.overrides = Fields {
        input_price: Some(dec!(1)),
        output_price: Some(dec!(2)),
        ..Fields::default()
    };
    let fields = |e: &Entry| effective(e, &tiered_feed(), &org).unwrap().fields;
    assert_eq!(fields(&e).price_tiers, None, "KPMR's tiers never reach it");
    e.overrides.price_tiers = Some(vec![PriceTier {
        context_above: 32_000,
        input_price: Some(dec!(3)),
        ..PriceTier::default()
    }]);
    e.overrides.cache_write_1h_price = Some(dec!(2.5));
    assert_eq!(
        fields(&e).price_tiers,
        Some(vec![PriceTier {
            context_above: 32_000,
            input_price: Some(dec!(3)),
            cache_write_1h_price: Some(dec!(2.5)),
            ..PriceTier::default()
        }])
    );
}

#[test]
fn delisted_models_keep_their_last_known_values() {
    let snap = snapshot();
    let mut e = entry("openai", "gone-model");
    let mut last = snap.model("openai", "gpt-4o").unwrap().clone();
    last.id = "gone-model".into();
    e.last_known = Some(last);
    e.delisted = true;
    let x = effective(&e, &snap, &OrgProviders::default()).unwrap();
    assert_eq!(x.fields.input_price, Some(dec!(2.5)));
    let bare = effective(&entry("openai", "unknown"), &snap, &OrgProviders::default()).unwrap();
    assert_eq!(bare.fields, Fields::default());
}

#[test]
fn kpmr_marks_entries_deprecated_also_after_delisting() {
    let snap = snapshot();
    assert!(entry("openai", "gpt-4").is_deprecated(&snap));
    assert!(!entry("anthropic", "claude-sonnet-5-5").is_deprecated(&snap));
    assert!(!entry("openai", "unknown").is_deprecated(&snap));
    let mut gone = entry("openai", "gone-model");
    let mut last = snap.model("openai", "gpt-4").unwrap().clone();
    last.id = "gone-model".into();
    gone.last_known = Some(last);
    gone.delisted = true;
    assert!(gone.is_deprecated(&snap));
}

#[test]
fn availability_reads_back_what_it_writes() {
    for a in [Availability::Available, Availability::Unavailable] {
        assert_eq!(Availability::parse(a.as_str()), Some(a));
    }
    assert_eq!(Availability::parse("unchecked"), None);
    let mut e = entry("anthropic", "claude-sonnet-4-5");
    assert!(!e.is_unavailable());
    e.availability = Some(Availability::Unavailable);
    assert!(e.is_unavailable());
    let cached = serde_json::json!({
        "id": e.id, "provider": "anthropic", "model_id": "claude-sonnet-4-5",
        "overrides": {}, "custom": false, "delisted": false, "last_known": null
    });
    let old: Entry = serde_json::from_value(cached).unwrap();
    assert_eq!(old.availability, None);
}

#[test]
fn patches_set_and_remove_overrides() {
    let mut f = Fields {
        input_price: Some(dec!(1)),
        ..Fields::default()
    };
    let patch =
        serde_json::json!({ "input_price": null, "output_price": "2.50", "efforts": ["low"] });
    f.patch(patch.as_object().unwrap()).unwrap();
    assert_eq!(f.input_price, None);
    assert_eq!(f.output_price, Some(dec!(2.5)));
    assert_eq!(f.set_names(), ["output_price", "efforts"]);
    let bad = serde_json::json!({ "colour": "red" });
    assert_eq!(
        f.patch(bad.as_object().unwrap()).unwrap_err().field,
        "colour"
    );
    let wrong = serde_json::json!({ "context_limit": "big" });
    assert_eq!(
        f.patch(wrong.as_object().unwrap()).unwrap_err().field,
        "context_limit"
    );
    for refused in ["+5", "5.", "1_000", " 5", "free"] {
        let price = serde_json::json!({ "efforts": ["low"], "cache_read_price": refused });
        let error = f.patch(price.as_object().unwrap()).unwrap_err();
        assert_eq!(error.field, "cache_read_price", "{refused:?}");
        assert_eq!(
            error.message,
            "`cache_read_price` has a value of the wrong type or form."
        );
    }
    assert_eq!(serde_json::to_value(&f).unwrap()["output_price"], "2.5");
}

#[test]
fn long_context_prices_are_set_by_hand_and_checked() {
    let openai = &ProviderRef::BuiltIn(provider::provider("openai").unwrap());
    let mut f = Fields::default();
    let patch = serde_json::json!({ "price_tiers": [
        { "context_above": 128000, "input_price": "4", "output_price": 16 },
        { "context_above": 256000, "input_price": "6", "cache_write_1h_price": null }
    ]});
    f.patch(patch.as_object().unwrap()).unwrap();
    assert_eq!(f.validate(openai), Ok(()));
    assert_eq!(f.set_names(), ["price_tiers"]);
    let tiers = f.price_tiers.clone().unwrap();
    assert_eq!(tiers[0].output_price, Some(dec!(16)));
    assert_eq!(tiers[1].input_price, Some(dec!(6)));
    assert_eq!(
        serde_json::to_value(&f).unwrap()["price_tiers"],
        serde_json::json!([
            { "context_above": 128000, "input_price": "4", "output_price": "16" },
            { "context_above": 256000, "input_price": "6" }
        ])
    );
    for wrong in [
        serde_json::json!({ "price_tiers": [{ "input_price": "4" }] }),
        serde_json::json!({ "price_tiers": [{ "context_above": 1, "input": "4" }] }),
        serde_json::json!({ "price_tiers": [{ "context_above": 1, "input_price": 0.5 }] }),
        serde_json::json!({ "price_tiers": { "context_above": 1 } }),
    ] {
        let error = f.patch(wrong.as_object().unwrap()).unwrap_err();
        assert_eq!(error.field, "price_tiers", "{wrong}");
        assert_eq!(
            error.message,
            "`price_tiers` has a value of the wrong type or form."
        );
    }
    let tier = |context_above: u64, input: Decimal| PriceTier {
        context_above,
        input_price: Some(input),
        ..PriceTier::default()
    };
    let check = |tiers: Vec<PriceTier>| {
        Fields {
            price_tiers: Some(tiers),
            ..Fields::default()
        }
        .validate(openai)
    };
    let order = "`price_tiers` takes up to 16 tiers, their `context_above` positive and rising.";
    for refused in [
        vec![tier(256_000, dec!(6)), tier(128_000, dec!(4))],
        vec![tier(128_000, dec!(4)), tier(128_000, dec!(6))],
        vec![tier(0, dec!(4))],
        (1..=17).map(|n| tier(n * 1000, dec!(1))).collect(),
    ] {
        let error = check(refused).unwrap_err();
        assert_eq!(
            (error.field.as_str(), error.message.as_str()),
            ("price_tiers", order)
        );
    }
    assert_eq!(
        check((1..=16).map(|n| tier(n * 1000, dec!(1))).collect()),
        Ok(())
    );
    assert_eq!(check(Vec::new()), Ok(()));
    let error = check(vec![tier(1000, dec!(0.0000000001))]).unwrap_err();
    assert_eq!(
        error.message,
        "`price_tiers` must be 0 to 1,000,000 USD per million tokens, at most 9 decimals."
    );
}

#[test]
fn values_are_checked() {
    let openai = &ProviderRef::BuiltIn(provider::provider("openai").unwrap());
    let anthropic = &ProviderRef::BuiltIn(provider::provider("anthropic").unwrap());
    let ok = Fields {
        input_modalities: Some(vec!["text".into(), "image".into()]),
        efforts: Some(vec!["low".into()]),
        egress_dialect: Some(DialectId::OpenAiChat),
        ..Fields::default()
    };
    assert_eq!(ok.validate(openai), Ok(()));
    let field = |f: Fields, p| f.validate(p).unwrap_err().field;
    assert_eq!(
        field(
            Fields {
                egress_dialect: Some(DialectId::OpenAiChat),
                ..Fields::default()
            },
            anthropic
        ),
        "egress_dialect"
    );
    assert_eq!(
        field(
            Fields {
                input_modalities: Some(vec!["smell".into()]),
                ..Fields::default()
            },
            openai
        ),
        "input_modalities"
    );
    assert_eq!(
        field(
            Fields {
                efforts: Some(vec!["low".into(), "low".into()]),
                ..Fields::default()
            },
            openai
        ),
        "efforts"
    );
    assert_eq!(
        field(
            Fields {
                adaptive_thinking: Some(true),
                ..Fields::default()
            },
            openai
        ),
        "adaptive_thinking"
    );
    assert_eq!(
        field(
            Fields {
                input_price: Some(dec!(0.0000000001)),
                ..Fields::default()
            },
            openai
        ),
        "input_price"
    );
    assert_eq!(
        field(
            Fields {
                release_date: Some("soon".into()),
                ..Fields::default()
            },
            openai
        ),
        "release_date"
    );
    let err = Fields::default().validate_custom().unwrap_err();
    assert_eq!(err.field, "input_modalities");
    assert!(err.message.contains("egress_dialect"));
    let custom = Fields {
        input_modalities: Some(vec!["text".into()]),
        output_modalities: Some(vec!["text".into()]),
        context_limit: Some(8000),
        output_limit: Some(1000),
        input_price: Some(dec!(1)),
        output_price: Some(dec!(2)),
        egress_dialect: Some(DialectId::OpenAiChat),
        ..Fields::default()
    };
    assert_eq!(custom.validate_custom(), Ok(()));
    let embeddings = Fields {
        output_modalities: Some(vec!["embedding".into()]),
        output_limit: None,
        output_price: Some(dec!(0)),
        egress_dialect: Some(DialectId::OpenAiEmbeddings),
        ..custom.clone()
    };
    assert_eq!(embeddings.validate_custom(), Ok(()));
    assert_eq!(embeddings.validate(openai), Ok(()));
    let mixed = Fields {
        egress_dialect: Some(DialectId::OpenAiChat),
        ..embeddings.clone()
    };
    assert_eq!(mixed.validate(openai).unwrap_err().field, "egress_dialect");
    let chat = Fields {
        output_limit: None,
        ..custom
    };
    assert_eq!(chat.validate_custom().unwrap_err().field, "output_limit");
}

fn alias(name: impl Into<String>, target: Uuid) -> Alias {
    Alias {
        id: target,
        name: name.into(),
        route: Step::model(CatalogueModelId::from_uuid(target)),
    }
}

fn target(catalogue: &Catalogue, name: &str) -> Result<(Uuid, Option<Via>), ResolveError> {
    catalogue.resolve(name).map(|r| match r {
        Resolved::Model(e, v) => (e.id, Some(v)),
        Resolved::Alias(a) => (a.route.primary().map_or(Uuid::nil(), |m| m.uuid()), None),
    })
}

#[test]
fn names_resolve_alias_then_prefixed_then_native() {
    let gpt = entry("openai", "gpt-4o");
    let claude = entry("anthropic", "claude-sonnet-4-5");
    let entries = vec![gpt.clone(), claude.clone()];
    let aliases = vec![alias("chat-default", claude.id), alias("gpt-4o", claude.id)];
    let catalogue = Catalogue::new(entries.clone(), aliases);
    let r = |n: &str| target(&catalogue, n);
    assert_eq!(r("chat-default"), Ok((claude.id, None)));
    assert_eq!(r("gpt-4o"), Ok((claude.id, None)));
    assert_eq!(r("openai/gpt-4o"), Ok((gpt.id, Some(Via::Prefixed))));
    assert_eq!(r("claude-sonnet-4-5"), Ok((claude.id, Some(Via::Native))));
    assert!(matches!(r("gpt-5"), Err(ResolveError::NotInCatalogue(_))));
    assert!(r("anthropic/claude-opus-4-6").is_err());
    let twins = Catalogue::new(
        vec![entry("openai", "same"), entry("anthropic", "same")],
        vec![],
    );
    let err = twins.resolve("same").unwrap_err();
    assert!(err.to_string().contains("openai/same"), "{err}");
    assert_eq!(twins.sharing("same"), 2);
    assert!(catalogue.shadows("gpt-4o", &snapshot()));
    assert!(catalogue.shadows("openai/gpt-4o", &snapshot()));
    assert!(Catalogue::default().shadows("gpt-5", &snapshot()));
    assert!(!catalogue.shadows("chat-default", &snapshot()));
    assert_eq!(
        catalogue
            .aliases_of(claude.id)
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["chat-default", "gpt-4o"]
    );
    assert_eq!(catalogue.aliases_of(gpt.id).count(), 0);
    assert_eq!(catalogue.entry(gpt.id), Some(&gpt));
    assert!(super::resolve::validate_alias_name("a/b").is_err());
    assert!(super::resolve::validate_alias_name("fast chat").is_err());
    assert!(super::resolve::validate_alias_name("gpt-4o\u{200B}").is_err());
    assert!(super::resolve::validate_alias_name("chat\u{202E}tset").is_err());
}

#[test]
fn an_alias_this_release_cant_read_keeps_its_name_from_the_model_it_hides() {
    let gpt = entry("openai", "gpt-4o");
    let claude = entry("anthropic", "claude-sonnet-4-5");
    let unreadable = |name: &str| UnreadableAlias {
        id: Uuid::nil(),
        name: name.into(),
        models: BTreeSet::from([CatalogueModelId::from_uuid(claude.id)]),
    };
    let catalogue = Catalogue::new(
        vec![gpt.clone(), claude.clone()],
        vec![alias("chat-default", claude.id), alias("fast", claude.id)],
    )
    .with_unreadable(vec![
        unreadable("gpt-4o"),
        unreadable("Private_Chat"),
        unreadable("FAST"),
    ]);
    let r = |n: &str| target(&catalogue, n);
    for (name, means) in [
        ("gpt-4o", "gpt-4o"),
        ("GPT 4o", "gpt-4o"),
        ("private chat", "Private_Chat"),
    ] {
        let e = r(name).unwrap_err();
        assert_eq!(e, unreadable(means).refused(), "{name}");
        assert!(e.to_string().contains("update Kaeso"), "{e}");
    }
    assert_eq!(r("openai/gpt-4o"), Ok((gpt.id, Some(Via::Prefixed))));
    assert_eq!(r("fast"), Ok((claude.id, None)), "its exact name");
    assert_eq!(
        r("Fast "),
        Err(ResolveError::SpelledLikeSeveral {
            name: "Fast ".into(),
            aliases: vec!["fast".into(), "FAST".into()],
        })
    );
    assert_eq!(r("Chat Default"), Ok((claude.id, None)));
}

#[test]
fn display_names_spell_out_as_alias_names() {
    for (name, spelled) in [
        ("opus-5.5", "opus-5.5"),
        ("Opus 5.5", "opus-5.5"),
        (" opus 5.5 ", "opus-5.5"),
        ("OPUS_5.5", "opus-5.5"),
        ("Opus  5.5", "opus-5.5"),
        ("Opus\t5.5\n", "opus-5.5"),
        ("Opus\u{00A0}5.5", "opus-5.5"),
        ("Opus - 5.5", "opus-5.5"),
        ("opus--5.5", "opus-5.5"),
        ("opus_-_5.5", "opus-5.5"),
        ("GPT-5.4 Mini", "gpt-5.4-mini"),
        ("_fast", "-fast"),
        ("fast_ ", "fast-"),
        ("Über Modell", "über-modell"),
        ("ΟΔΟΣ", "οδος"),
        ("İzmir", "i\u{307}zmir"),
        ("openai/GPT 4o", "openai/gpt-4o"),
        ("", ""),
        ("   ", ""),
    ] {
        assert_eq!(spelling(name), spelled, "{name:?}");
        assert_eq!(
            spelling(spelled),
            spelled,
            "{spelled:?} spells out as itself"
        );
    }
}

#[test]
fn a_name_nothing_knows_reaches_the_alias_it_spells() {
    let opus = entry("anthropic", "claude-opus-5-5");
    let gpt = entry("openai", "gpt-4o");
    let catalogue = Catalogue::new(
        vec![opus.clone(), gpt.clone()],
        vec![alias("opus-5.5", opus.id), alias("Fast_Chat", gpt.id)],
    );
    let r = |n: &str| target(&catalogue, n);
    for name in [
        "opus-5.5",
        "Opus 5.5",
        " opus 5.5 ",
        "OPUS_5.5",
        "Opus  5.5",
        "opus--5.5",
    ] {
        assert_eq!(r(name), Ok((opus.id, None)), "{name:?}");
    }
    for name in [
        "Fast_Chat",
        "fast chat",
        "Fast Chat",
        "fast-chat",
        "FAST-CHAT",
    ] {
        assert_eq!(r(name), Ok((gpt.id, None)), "{name:?}");
    }
    for name in ["Opus 5", "opus.5.5", "GPT-4o", "OpenAI/GPT-4o", "opus-5.5x"] {
        assert_eq!(
            r(name),
            Err(ResolveError::NotInCatalogue(name.to_owned())),
            "{name:?} spells no alias and is no exact model"
        );
    }
}

#[test]
fn exact_names_come_before_spelled_out_ones() {
    let gpt = entry("openai", "gpt-4o");
    let mini = entry("openai", "gpt-4o-mini");
    let claude = entry("anthropic", "claude-sonnet-4-5");
    let twins = [entry("openai", "same"), entry("anthropic", "same")];
    let catalogue = Catalogue::new(
        vec![
            gpt.clone(),
            mini.clone(),
            claude.clone(),
            twins[0].clone(),
            twins[1].clone(),
        ],
        vec![
            alias("GPT_4o", claude.id),
            alias("Gpt-4o-Mini", claude.id),
            alias("SAME", claude.id),
            alias("openai-gpt-4o", claude.id),
        ],
    );
    let r = |n: &str| target(&catalogue, n);
    assert_eq!(r("gpt-4o"), Ok((gpt.id, Some(Via::Native))));
    assert_eq!(r("openai/gpt-4o"), Ok((gpt.id, Some(Via::Prefixed))));
    assert_eq!(r("gpt-4o-mini"), Ok((mini.id, Some(Via::Native))));
    assert_eq!(r("GPT_4o"), Ok((claude.id, None)));
    assert_eq!(r("GPT 4o"), Ok((claude.id, None)));
    assert_eq!(r("gpt 4o mini"), Ok((claude.id, None)));
    assert!(
        matches!(r("same"), Err(ResolveError::Ambiguous { .. })),
        "a model id two providers serve stays ambiguous though an alias spells it"
    );
    assert_eq!(r("Same"), Ok((claude.id, None)));
    assert_eq!(r("OpenAI GPT 4o"), Ok((claude.id, None)));
}

#[test]
fn a_spelling_two_aliases_share_reaches_neither() {
    let opus = entry("anthropic", "claude-opus-5-5");
    let sonnet = entry("anthropic", "claude-sonnet-4-5");
    let catalogue = Catalogue::new(
        vec![opus.clone(), sonnet.clone()],
        vec![alias("opus-5.5", opus.id), alias("Opus_5.5", sonnet.id)],
    );
    let r = |n: &str| target(&catalogue, n);
    assert_eq!(r("opus-5.5"), Ok((opus.id, None)));
    assert_eq!(r("Opus_5.5"), Ok((sonnet.id, None)));
    let err = r("Opus 5.5").unwrap_err();
    assert_eq!(
        err,
        ResolveError::SpelledLikeSeveral {
            name: "Opus 5.5".into(),
            aliases: vec!["opus-5.5".into(), "Opus_5.5".into()],
        }
    );
    assert_eq!(
        err.to_string(),
        "`Opus 5.5` reads as several aliases: opus-5.5, Opus_5.5"
    );
}

#[test]
fn model_ids_with_a_slash_resolve_prefixed_and_native() {
    let oss = entry("groq", "openai/gpt-oss-20b");
    let qwen = entry("groq", "qwen/qwen3.8-27b");
    let entries = vec![oss.clone(), qwen.clone()];
    let catalogue_entries = Catalogue::new(entries.clone(), vec![]);
    let r = |n: &str| catalogue_entries.resolve_model(n).map(|(e, v)| (e.id, v));
    assert_eq!(r("groq/openai/gpt-oss-20b"), Ok((oss.id, Via::Prefixed)));
    assert_eq!(r("openai/gpt-oss-20b"), Ok((oss.id, Via::Native)));
    assert_eq!(r("qwen/qwen3.8-27b"), Ok((qwen.id, Via::Native)));
    assert!(matches!(
        r("groq/gpt-oss-20b"),
        Err(ResolveError::NotInCatalogue(_))
    ));
    let gpt = entry("openai", "gpt-oss-20b");
    let both = vec![oss.clone(), gpt.clone()];
    let catalogue_both = Catalogue::new(both.clone(), vec![]);
    let r = |n: &str| catalogue_both.resolve_model(n).map(|(e, v)| (e.id, v));
    assert_eq!(r("openai/gpt-oss-20b"), Ok((gpt.id, Via::Prefixed)));
    assert_eq!(r("groq/openai/gpt-oss-20b"), Ok((oss.id, Via::Prefixed)));
}

#[test]
fn model_ids_with_slashes_resolve_natively_and_with_their_provider_prefix() {
    let qwen = entry("togetherai", "Qwen/Qwen3.5-9B");
    let oss = entry("togetherai", "openai/gpt-oss-120b");
    let entries = vec![qwen.clone(), oss.clone(), entry("openai", "gpt-4o")];
    let catalogue_entries = Catalogue::new(entries.clone(), vec![]);
    let r = |n: &str| catalogue_entries.resolve_model(n).map(|(e, v)| (e.id, v));
    assert_eq!(r("Qwen/Qwen3.5-9B"), Ok((qwen.id, Via::Native)));
    assert_eq!(
        r("togetherai/Qwen/Qwen3.5-9B"),
        Ok((qwen.id, Via::Prefixed))
    );
    assert_eq!(r("openai/gpt-oss-120b"), Ok((oss.id, Via::Native)));
    assert_eq!(
        r("togetherai/openai/gpt-oss-120b"),
        Ok((oss.id, Via::Prefixed))
    );
    assert!(matches!(
        r("togetherai/Qwen3.5-9B"),
        Err(ResolveError::NotInCatalogue(_))
    ));
}

#[test]
fn model_ids_with_slashes_and_colons_resolve_natively_or_with_their_provider_prefix() {
    let free = entry("openrouter", "nvidia/nemotron-3.5-lightning:free");
    let sonnet = entry("openrouter", "anthropic/claude-sonnet-4.5");
    let entries = vec![free.clone(), sonnet.clone()];
    let catalogue_entries = Catalogue::new(entries.clone(), vec![]);
    let r = |n: &str| catalogue_entries.resolve_model(n).map(|(e, v)| (e.id, v));
    assert_eq!(
        r("nvidia/nemotron-3.5-lightning:free"),
        Ok((free.id, Via::Native))
    );
    assert_eq!(
        r("openrouter/nvidia/nemotron-3.5-lightning:free"),
        Ok((free.id, Via::Prefixed))
    );
    assert_eq!(
        r("anthropic/claude-sonnet-4.5"),
        Ok((sonnet.id, Via::Native))
    );
    assert!(matches!(
        r("nvidia/nemotron-3.5-lightning"),
        Err(ResolveError::NotInCatalogue(_))
    ));
}

#[test]
fn a_provider_prefix_wins_over_a_native_id_that_reads_the_same() {
    let routed = entry("openrouter", "openai/gpt-4o");
    let direct = entry("openai", "gpt-4o");
    let both = vec![routed.clone(), direct.clone()];
    let catalogue_both = Catalogue::new(both.clone(), vec![]);
    let r = |n: &str| catalogue_both.resolve_model(n).map(|(e, v)| (e.id, v));
    assert_eq!(r("openai/gpt-4o"), Ok((direct.id, Via::Prefixed)));
    assert_eq!(
        r("openrouter/openai/gpt-4o"),
        Ok((routed.id, Via::Prefixed))
    );
    assert_eq!(r("gpt-4o"), Ok((direct.id, Via::Native)));
    let only = vec![routed.clone()];
    let catalogue_only = Catalogue::new(only.clone(), vec![]);
    let r = |n: &str| catalogue_only.resolve_model(n).map(|(e, v)| (e.id, v));
    assert_eq!(r("openai/gpt-4o"), Ok((routed.id, Via::Native)));
}

#[test]
fn every_name_form_of_a_model_a_key_may_not_use_resolves_to_it_or_to_nothing() {
    let allowed = entry("openai", "gpt-4o-mini");
    let forbidden = entry("openai", "gpt-4o");
    let routed = entry("openrouter", "openai/gpt-4o");
    let cat = Catalogue::new(
        vec![allowed.clone(), forbidden.clone(), routed.clone()],
        vec![
            alias("cheap", allowed.id),
            alias("gpt-4o-mini-x", forbidden.id),
        ],
    );
    let key: BTreeSet<Uuid> = [allowed.id].into();
    let access = Access {
        member: None,
        key: Some(&key),
    };
    for name in [
        "gpt-4o",
        "openai/gpt-4o",
        "openrouter/openai/gpt-4o",
        "gpt-4o-mini-x",
        "GPT-4O",
        "openai/GPT-4o",
        "gpt\u{2010}4o",
        "gpt-4o\u{200b}",
        " gpt-4o",
        "openai//gpt-4o",
        "openai/gpt-4o/",
    ] {
        if let Ok((e, _)) = target(&cat, name) {
            assert_ne!(e, allowed.id, "{name} resolved to the allowed model");
            assert_eq!(access.check(e), Err(AccessLevel::Key), "{name} passed");
        }
    }
    assert!(access.allows(target(&cat, "cheap").unwrap().0));
}

#[test]
fn access_lists_narrow_level_by_level() {
    let (a, b, c) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let all = Access::default();
    assert!(all.allows(a));
    let member: BTreeSet<Uuid> = [a, b].into();
    let key: BTreeSet<Uuid> = [b].into();
    let narrowed = Access {
        member: Some(&member),
        key: Some(&key),
    };
    assert_eq!(narrowed.check(a), Err(AccessLevel::Key));
    assert_eq!(narrowed.check(b), Ok(()));
    assert_eq!(narrowed.check(c), Err(AccessLevel::Member));
    assert_eq!(super::resolve::check_subset(&key, Some(&member)), Ok(()));
    assert_eq!(
        super::resolve::check_subset(&[c].into(), Some(&member)),
        Err(c)
    );
    assert_eq!(super::resolve::check_subset(&[c].into(), None), Ok(()));
}

fn user(blocks: Vec<Block>) -> GenerateRequest {
    GenerateRequest::new("m").with_message(Message::new(Role::User, blocks))
}

fn with_effort(effort: &str) -> GenerateRequest {
    let mut g = user(vec![Block::text("hi")]);
    let mut r = ReasoningConfig::default();
    r.effort = Some(ReasoningEffort::from_wire(effort));
    g.reasoning = Some(r);
    g
}

fn check(g: GenerateRequest, ingress: DialectId, e: &Effective) -> Result<Request, String> {
    let mut req = Request::Generate(g);
    prepare(&mut req, ingress, e)
        .map(|_| req)
        .map_err(|u| u.message)
}

#[test]
fn a_schema_for_a_model_without_structured_output_goes_as_json_mode_where_its_provider_has_one() {
    let deepseek = eff(&entry("deepseek", "deepseek-flash"));
    let schema = r#"{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}"#;
    let mut g = user(vec![Block::text("A cat?")]);
    let mut spec = JsonSchemaSpec::new(RawJson::from_string(schema.into()).unwrap());
    spec.description = Some("A pet.".into());
    g.output = OutputSpec::JsonSchema(spec);
    for (ingress, field) in [
        (DialectId::OpenAiChat, "response_format"),
        (DialectId::OpenAiResponses, "text.format"),
        (DialectId::Gemini, "generationConfig.responseJsonSchema"),
    ] {
        let mut req = Request::Generate(g.clone());
        let plan = prepare(&mut req, ingress, &deepseek).unwrap();
        assert_eq!(plan.adapted, [field], "{ingress}");
        let Request::Generate(sent) = &req else {
            panic!()
        };
        assert_eq!(sent.output, OutputSpec::JsonObject);
        let Some(Block::Text(t)) = sent.system.last() else {
            panic!("{:?}", sent.system)
        };
        assert_eq!(
            t.text,
            format!(
                "Answer with one JSON object that matches this JSON schema, and nothing else: {schema} It is for: A pet."
            )
        );
    }

    let mut native = entry("deepseek", "deepseek-flash");
    native.overrides.egress_dialect = Some(DialectId::AnthropicMessages);
    let err = check(g.clone(), DialectId::OpenAiChat, &eff(&native)).unwrap_err();
    assert!(
        err.contains("structured output"),
        "DeepSeek's Messages API has no JSON mode: {err}"
    );
    let gpt35 = eff(&entry("openai", "gpt-3.5-turbo"));
    let err = check(g, DialectId::OpenAiChat, &gpt35).unwrap_err();
    assert!(
        err.contains("structured output"),
        "no JSON mode in the profile: {err}"
    );
}

fn gemini(config: serde_json::Value) -> Request {
    let body = serde_json::json!({
        "contents": [{"role": "user", "parts": [{"text": "A cat?"}]}],
        "generationConfig": config
    });
    let mut req = kaeso_codecs::dispatch::decode_request(
        DialectId::Gemini,
        kaeso_kpp::RequestKind::Generate,
        body.to_string().as_bytes(),
        &kaeso_codecs::HeaderList::new(),
    )
    .unwrap();
    if let Request::Generate(g) = &mut req {
        g.model = "deepseek-flash".into();
    }
    req
}

// Each definition branches twice into the next, so a walk without a bound visits 2^depth nodes.
fn wide_and_deep(depth: usize) -> serde_json::Value {
    let mut defs = serde_json::Map::new();
    for i in 0..depth {
        let next = serde_json::json!({"$ref": format!("#/$defs/D{}", i + 1)});
        defs.insert(format!("D{i}"), serde_json::json!({"anyOf": [next, next]}));
    }
    defs.insert(
        format!("D{depth}"),
        serde_json::json!({"type": "object", "properties": {}}),
    );
    serde_json::json!({"$ref": "#/$defs/D0", "$defs": defs})
}

#[test]
fn a_gemini_schema_reaches_json_mode_as_json_schema_and_only_with_an_object_root() {
    let deepseek = eff(&entry("deepseek", "deepseek-flash"));
    let mut req = gemini(serde_json::json!({
        "responseMimeType": "application/json",
        "responseSchema": {"type": "OBJECT", "properties": {"name": {"type": "STRING"}}}
    }));
    let plan = prepare(&mut req, DialectId::Gemini, &deepseek).unwrap();
    assert_eq!(plan.adapted, ["generationConfig.responseSchema"]);
    let Request::Generate(g) = &req else { panic!() };
    let Some(Block::Text(t)) = g.system.last() else {
        panic!("{:?}", g.system)
    };
    let (_, sent) = t.text.split_once("nothing else: ").unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(sent).unwrap(),
        serde_json::json!({"type": "object", "properties": {"name": {"type": "string"}}}),
        "OpenAPI types become JSON Schema's"
    );

    let mut list = gemini(serde_json::json!({
        "responseMimeType": "application/json",
        "responseJsonSchema": {"type": "array", "items": {"type": "string"}}
    }));
    let err = prepare(&mut list, DialectId::Gemini, &deepseek).unwrap_err();
    assert_eq!(
        err.capability, "structured output",
        "JSON mode answers with an object"
    );
    assert_eq!(err.param, Some("generationConfig.responseJsonSchema"));

    let pet = serde_json::json!({"type": "object", "properties": {"name": {"type": "string"}}});
    let toy = serde_json::json!({"type": "object", "properties": {"price": {"type": "number"}}, "required": ["price"]});
    for (schema, takes) in [
        (
            serde_json::json!({"$ref": "#/definitions/Pet", "definitions": {"Pet": pet}}),
            true,
        ),
        (
            serde_json::json!({"anyOf": [pet, {"$ref": "#/$defs/B"}], "$defs": {"B": pet}}),
            true,
        ),
        (
            serde_json::json!({"anyOf": [pet, {"type": "string"}]}),
            false,
        ),
        (serde_json::json!({"$ref": "#/$defs/Missing"}), false),
        (serde_json::json!({"$ref": "#"}), false),
        (serde_json::json!({"oneOf": [pet, toy]}), true),
        (wide_and_deep(24), false),
    ] {
        let mut req = gemini(serde_json::json!({
            "responseMimeType": "application/json",
            "responseJsonSchema": schema
        }));
        assert_eq!(
            prepare(&mut req, DialectId::Gemini, &deepseek).is_ok(),
            takes,
            "{schema}"
        );
    }
}

#[test]
fn capabilities_are_checked_before_sending() {
    let gpt35 = eff(&entry("openai", "gpt-3.5-turbo"));
    let gpt4o = eff(&entry("openai", "gpt-4o"));
    let image = user(vec![Block::image(
        Source::base64("image/png", "AAAA").unwrap(),
    )]);
    let err = check(image.clone(), DialectId::OpenAiChat, &gpt35).unwrap_err();
    assert!(
        err.contains("gpt-3.5-turbo") && err.contains("images"),
        "{err}"
    );
    assert!(check(image, DialectId::OpenAiChat, &gpt4o).is_ok());
    let pdf = user(vec![Block::Document(DocumentBlock::new(
        Source::base64("application/pdf", "AAAA").unwrap(),
    ))]);
    let mini = eff(&entry("openai", "gpt-5-mini"));
    assert!(
        check(pdf.clone(), DialectId::AnthropicMessages, &mini)
            .unwrap_err()
            .contains("PDF")
    );
    assert!(check(pdf, DialectId::AnthropicMessages, &gpt4o).is_ok());
    let tools =
        user(vec![Block::text("hi")]).with_tool(ToolDef::Function(FunctionTool::new("f", None)));
    assert!(
        check(tools, DialectId::OpenAiChat, &gpt35)
            .unwrap_err()
            .contains("tool calling")
    );
    let mut schema = user(vec![Block::text("hi")]);
    schema.output = OutputSpec::JsonSchema(JsonSchemaSpec::new(RawJson::empty_object()));
    assert!(
        check(schema, DialectId::OpenAiChat, &gpt35)
            .unwrap_err()
            .contains("structured output")
    );
    assert!(
        check(
            with_budget(2_048, ReasoningMode::Enabled),
            DialectId::AnthropicMessages,
            &gpt4o
        )
        .unwrap_err()
        .contains("reasoning")
    );
    let mut temp = user(vec![Block::text("hi")]);
    temp.sampling.temperature = Some(0.2);
    let gpt5 = eff(&entry("openai", "gpt-5"));
    let (req, names) = left_out(temp.clone(), DialectId::OpenAiChat, &gpt5);
    assert_eq!(names, ["temperature"]);
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(g.sampling.temperature, None);
    temp.sampling.temperature = Some(1.0);
    assert!(
        left_out(temp.clone(), DialectId::OpenAiChat, &gpt5)
            .1
            .is_empty()
    );
    let sonnet55 = eff(&entry("anthropic", "claude-sonnet-5-5"));
    let mut sampled = temp;
    sampled.sampling.top_p = Some(0.9);
    sampled.sampling.top_k = Some(5);
    let (req, names) = left_out(sampled.clone(), DialectId::AnthropicMessages, &sonnet55);
    assert_eq!(names, ["top_p", "top_k"]);
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(
        (g.sampling.temperature, g.sampling.top_p, g.sampling.top_k),
        (Some(1.0), None, None)
    );
    sampled.sampling.temperature = Some(0.2);
    assert_eq!(
        left_out(sampled.clone(), DialectId::Gemini, &sonnet55).1,
        [
            "generationConfig.temperature",
            "generationConfig.topP",
            "generationConfig.topK"
        ]
    );
    let bedrock = eff(&entry("amazon-bedrock", "us.anthropic.claude-sonnet-5"));
    assert_eq!(
        left_out(sampled.clone(), DialectId::OpenAiChat, &bedrock).1,
        ["temperature", "top_p", "top_k"]
    );
    let mut without_k = sampled.clone();
    without_k.sampling.top_k = None;
    let (req, names) = left_out(without_k, DialectId::OpenAiChat, &gpt5);
    assert_eq!(
        names,
        ["temperature"],
        "a model other than Claude that takes only its default temperature keeps `top_p`"
    );
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(g.sampling.top_p, Some(0.9));
    let haiku45 = eff(&entry("anthropic", "claude-haiku-4-5"));
    assert!(
        left_out(sampled, DialectId::AnthropicMessages, &haiku45)
            .1
            .is_empty(),
        "a model that takes sampling settings keeps them"
    );
    let embed = eff(&entry("openai", "text-embedding-3-small"));
    assert!(
        check(user(vec![Block::text("x")]), DialectId::OpenAiChat, &embed)
            .unwrap_err()
            .contains("embeddings model")
    );
    let mut e = Request::Embed(EmbedRequest::new("m", vec![EmbedInput::Text("x".into())]));
    assert_eq!(
        prepare(&mut e, DialectId::OpenAiEmbeddings, &embed)
            .unwrap()
            .dialect,
        DialectId::OpenAiEmbeddings
    );
    assert!(prepare(&mut e, DialectId::OpenAiEmbeddings, &gpt4o).is_err());
}

#[test]
fn a_capability_kpmr_does_not_know_goes_to_the_provider_and_only_a_known_no_is_refused() {
    let tools =
        || user(vec![Block::text("hi")]).with_tool(ToolDef::Function(FunctionTool::new("f", None)));
    let schema = || {
        let mut g = user(vec![Block::text("hi")]);
        g.output = OutputSpec::JsonSchema(JsonSchemaSpec::new(RawJson::empty_object()));
        g
    };
    let budget = || with_budget(2_048, ReasoningMode::Enabled);
    let mut unknown = eff(&entry("openai", "gpt-4o"));
    unknown.fields.tool_call = None;
    unknown.fields.structured_output = None;
    unknown.fields.reasoning = None;
    let sent = |g: GenerateRequest, ingress: DialectId| match check(g, ingress, &unknown) {
        Ok(Request::Generate(g)) => g,
        Ok(_) => panic!("a generation stays one"),
        Err(m) => panic!("an unknown capability is not a no: {m}"),
    };
    assert_eq!(sent(tools(), DialectId::OpenAiChat).tools.len(), 1);
    assert!(matches!(
        sent(schema(), DialectId::OpenAiChat).output,
        OutputSpec::JsonSchema(_)
    ));
    assert_eq!(
        sent(budget(), DialectId::AnthropicMessages)
            .reasoning
            .and_then(|r| r.budget_tokens),
        Some(2_048)
    );

    let mut refuses = unknown;
    refuses.fields.tool_call = Some(false);
    refuses.fields.structured_output = Some(false);
    refuses.fields.reasoning = Some(false);
    let name = refuses.model_id.clone();
    assert_eq!(
        check(tools(), DialectId::OpenAiChat, &refuses).unwrap_err(),
        format!("The model `{name}` does not support tool calling.")
    );
    assert_eq!(
        check(schema(), DialectId::OpenAiChat, &refuses).unwrap_err(),
        format!("The model `{name}` does not support structured output (a JSON schema).")
    );
    assert_eq!(
        check(budget(), DialectId::AnthropicMessages, &refuses).unwrap_err(),
        format!("The model `{name}` does not support reasoning.")
    );
}

#[test]
fn a_schema_for_a_model_kpmr_knows_nothing_about_goes_as_a_schema_to_a_provider_with_json_mode() {
    let mut deepseek = eff(&entry("deepseek", "deepseek-flash"));
    deepseek.fields.structured_output = None;
    let mut g = user(vec![Block::text("A cat?")]);
    g.output = OutputSpec::JsonSchema(JsonSchemaSpec::new(
        RawJson::from_string(r#"{"type":"object"}"#.into()).unwrap(),
    ));
    let Request::Generate(sent) = check(g, DialectId::OpenAiChat, &deepseek).unwrap() else {
        panic!()
    };
    assert!(matches!(sent.output, OutputSpec::JsonSchema(_)));
}

#[test]
fn audio_and_video_need_a_model_that_takes_them() {
    let gpt4o = eff(&entry("openai", "gpt-4o"));
    let gemini = eff(&entry("google", "gemini-3.5-flash"));
    let minimax = eff(&entry("minimax", "MiniMax-M3"));
    let audio = user(vec![Block::audio(
        Source::base64("audio/wav", "UklGRg==").unwrap(),
    )]);
    let video = user(vec![Block::video(Source::Url(
        "https://www.youtube.com/watch?v=UTdfxFyOQTI".into(),
    ))]);
    let err = check(audio.clone(), DialectId::OpenAiChat, &gpt4o).unwrap_err();
    assert_eq!(err, "The model `gpt-4o` does not accept audio.");
    assert!(check(audio.clone(), DialectId::OpenAiChat, &gemini).is_ok());
    assert_eq!(
        check(audio, DialectId::Gemini, &minimax).unwrap_err(),
        "The model `MiniMax-M3` does not accept audio."
    );
    assert_eq!(
        check(video.clone(), DialectId::Gemini, &gpt4o).unwrap_err(),
        "The model `gpt-4o` does not accept video."
    );
    assert!(check(video.clone(), DialectId::Gemini, &minimax).is_ok());
    let mut req = Request::Generate(video);
    let refused = prepare(&mut req, DialectId::Gemini, &gpt4o).unwrap_err();
    assert_eq!(refused.capability, "video input");
    assert_eq!(refused.param, Some("contents"));
}

#[test]
fn audio_and_image_output_need_a_model_that_writes_them() {
    use kaeso_kpp::{AudioOutput, Modality};
    let tts = eff(&entry("google", "gemini-3.1-flash-tts-preview"));
    let flash = eff(&entry("google", "gemini-3.5-flash"));
    let image = eff(&entry("google", "gemini-3.1-flash-image"));
    let mut speech = user(vec![Block::text("Say hi.")]);
    speech.output_modalities = vec![Modality::Text, Modality::Audio];
    speech.audio_output = Some(AudioOutput::new(Some("Kore".into()), None));
    assert!(check(speech.clone(), DialectId::OpenAiChat, &tts).is_ok());
    assert_eq!(
        check(speech.clone(), DialectId::OpenAiChat, &flash).unwrap_err(),
        "The model `gemini-3.5-flash` does not produce audio."
    );
    let mut req = Request::Generate(speech);
    assert_eq!(
        prepare(&mut req, DialectId::Gemini, &flash)
            .unwrap_err()
            .param,
        Some("generationConfig.responseModalities")
    );
    assert_eq!(
        check(user(vec![Block::text("Hi")]), DialectId::OpenAiChat, &tts).unwrap_err(),
        "The model `gemini-3.1-flash-tts-preview` does not produce text."
    );
    let mut draw = user(vec![Block::text("Draw a circle.")]);
    draw.output_modalities = vec![Modality::Text, Modality::Image];
    assert!(check(draw.clone(), DialectId::Gemini, &image).is_ok());
    assert_eq!(
        check(draw, DialectId::Gemini, &flash).unwrap_err(),
        "The model `gemini-3.5-flash` does not produce images."
    );
}

fn effort_of(req: &Request) -> Option<&ReasoningEffort> {
    match req {
        Request::Generate(g) => g.reasoning.as_ref().and_then(|r| r.effort.as_ref()),
        _ => None,
    }
}

fn kept(effort: &str, ingress: DialectId, e: &Effective) {
    let req = check(with_effort(effort), ingress, e).unwrap();
    assert_eq!(
        effort_of(&req),
        Some(&ReasoningEffort::from_wire(effort)),
        "{effort}"
    );
}

fn left_out(g: GenerateRequest, ingress: DialectId, e: &Effective) -> (Request, Vec<String>) {
    let mut req = Request::Generate(g);
    let plan = prepare(&mut req, ingress, e).unwrap();
    (req, plan.left_out)
}

fn effort_left_out(effort: &str, ingress: DialectId, e: &Effective) -> Vec<String> {
    let (req, left_out) = left_out(with_effort(effort), ingress, e);
    assert_eq!(effort_of(&req), None, "{effort}");
    left_out
}

fn refused(effort: &str, ingress: DialectId, e: &Effective) -> String {
    let err = check(with_effort(effort), ingress, e).unwrap_err();
    assert!(err.contains(&format!("`{effort}` ")), "{effort}: {err}");
    err
}

fn nearest(
    effort: &str,
    ingress: DialectId,
    e: &Effective,
) -> (Option<ReasoningEffort>, Vec<String>) {
    let (level, _, adapted) = adapted(with_effort(effort), ingress, e);
    (level, adapted)
}

#[test]
fn a_model_that_lists_the_default_effort_takes_it_and_reasons_at_it_for_any_other() {
    use DialectId::OpenAiChat as C;
    let qwen = eff(&entry("groq", "qwen/qwen3.6-27b"));
    assert_eq!(
        qwen.fields.efforts.as_deref(),
        Some(["none".to_owned(), "default".to_owned()].as_slice())
    );
    kept("default", C, &qwen);
    kept("none", C, &qwen);
    let groq = &ProviderRef::BuiltIn(provider::provider("groq").unwrap());
    let edited = Fields {
        efforts: Some(vec!["none".into(), "default".into(), "low".into()]),
        ..Fields::default()
    };
    assert_eq!(
        edited.validate(groq),
        Ok(()),
        "an admin keeps `default` when editing the levels"
    );
    for asked in ["low", "high", "max"] {
        assert_eq!(
            nearest(asked, C, &qwen),
            (
                Some(ReasoningEffort::from_wire("default")),
                vec!["reasoning_effort".to_owned()]
            ),
            "{asked}"
        );
    }
    let codex = serde_json::json!({"model": "m", "input": "Hi", "reasoning": {"effort": "high"}});
    let (sent, _) = sent_to(&codex, DialectId::OpenAiResponses, &qwen).unwrap();
    assert_eq!(sent["reasoning_effort"], "default");
}

#[test]
fn a_release_month_without_a_day_dates_the_model_from_the_first_of_the_month() {
    let mut e = eff(&entry("openai", "gpt-4o"));
    for (release, created) in [
        ("2025-04", Some(1_743_465_600)),
        ("2025-04-15", Some(1_744_675_200)),
        ("2025-13", None),
        ("April 2025", None),
    ] {
        e.fields.release_date = Some(release.to_owned());
        assert_eq!(model_info("m", &e).created_at, created, "{release}");
    }
}

#[test]
fn an_effort_the_model_does_not_list_becomes_the_nearest_level_it_lists() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C, OpenAiResponses as R};
    let gpt5 = eff(&entry("openai", "gpt-5"));
    assert_eq!(
        nearest("xhigh", C, &gpt5),
        (
            Some(ReasoningEffort::High),
            vec!["reasoning_effort".to_owned()]
        )
    );
    kept("minimal", C, &gpt5);
    let haiku = eff(&entry("anthropic", "claude-haiku-4-5"));
    assert_eq!(
        effort_levels(&haiku, C),
        ["low", "medium", "high", "xhigh", "max"]
    );
    kept("medium", C, &haiku);
    kept("max", C, &haiku);
    assert_eq!(nearest("minimal", C, &haiku).0, Some(ReasoningEffort::Low));
    assert_eq!(effort_left_out("low", A, &haiku), ["output_config.effort"]);
    let sonnet46 = eff(&entry("anthropic", "claude-sonnet-4-6"));
    assert_eq!(
        nearest("xhigh", R, &sonnet46),
        (
            Some(ReasoningEffort::High),
            vec!["reasoning.effort".to_owned()]
        ),
        "the lower level on a tie"
    );
    kept("max", R, &sonnet46);
    kept("none", R, &sonnet46);
    refused("turbo", R, &sonnet46);
    let k3 = eff(&entry("moonshotai", "kimi-k3"));
    assert_eq!(
        nearest("medium", A, &k3),
        (
            Some(ReasoningEffort::Low),
            vec!["output_config.effort".to_owned()]
        )
    );
    let reasoning = eff(&entry("cohere", "command-a-reasoning-08-2025"));
    assert_eq!(effort_levels(&reasoning, C), ["none", "high"]);
    assert_eq!(
        nearest("low", C, &reasoning).0,
        Some(ReasoningEffort::High),
        "never `none` on a tie, which would turn reasoning off"
    );
    assert_eq!(
        nearest("medium", C, &reasoning).0,
        Some(ReasoningEffort::High)
    );
}

// A Codex thread whose request keeps the first effort, with the later ones in the conversation.
fn codex_thread(first: &str, later: &[&str]) -> Request {
    let mut input = vec![serde_json::json!({ "role": "user", "content": "Hi" })];
    for effort in later {
        input.push(serde_json::json!({ "type": "configuration_update", "reasoning": { "effort": effort } }));
        input.push(serde_json::json!({ "role": "user", "content": "Go on" }));
    }
    let body =
        serde_json::json!({ "model": "m", "reasoning": { "effort": first }, "input": input });
    kaeso_codecs::dispatch::decode_request(
        DialectId::OpenAiResponses,
        kaeso_kpp::RequestKind::Generate,
        &serde_json::to_vec(&body).unwrap(),
        &kaeso_codecs::HeaderList::new(),
    )
    .unwrap()
}

// One model of each provider for every way of fitting a request there is.
fn models_that_differ() -> Vec<Effective> {
    let known = snapshot();
    let none = OrgProviders::default();
    let mut seen = BTreeSet::new();
    let all = known.providers.iter();
    all.flat_map(|(provider, p)| p.models.keys().map(move |m| entry(provider, m)))
        .filter_map(|e| effective(&e, &known, &none))
        .filter(|e| {
            let f = &e.fields;
            let limits = (f.output_limit.map(|l| l < 30_000), f.structured_output);
            let thinks = (f.reasoning, f.adaptive_thinking, &f.efforts, f.temperature);
            let claude = e.model_id.contains("claude");
            seen.insert(format!(
                "{} {:?} {limits:?} {thinks:?} {claude}",
                e.provider.id(),
                e.dialect
            ))
        })
        .collect()
}

#[test]
fn a_request_others_hold_is_fitted_as_an_own_one_and_copied_only_when_it_changes() {
    let (a, c, r) = (
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
    );
    let said = serde_json::json!([{ "role": "user", "content": "Hi" }]);
    let schema =
        serde_json::json!({ "type": "object", "properties": { "a": { "type": "string" } } });
    let mut asked: Vec<(DialectId, Request)> = [
        (a, serde_json::json!({ "max_tokens": 100 })),
        (a, serde_json::json!({ "max_tokens": 200_000, "temperature": 0.2, "top_p": 0.5, "top_k": 4 })),
        (a, serde_json::json!({ "max_tokens": 100, "stop_sequences": ["END"], "metadata": { "user_id": "u".repeat(150) } })),
        (a, serde_json::json!({ "max_tokens": 9000, "thinking": { "type": "adaptive", "display": "summarized" }, "output_config": { "effort": "max" } })),
        (a, serde_json::json!({ "max_tokens": 9000, "thinking": { "type": "enabled", "budget_tokens": 2000 } })),
        (a, serde_json::json!({ "max_tokens": 9000, "thinking": { "type": "disabled" } })),
        (c, serde_json::json!({})),
        (c, serde_json::json!({ "max_completion_tokens": 5, "seed": 4, "stop": "END" })),
        (c, serde_json::json!({ "reasoning_effort": "xhigh", "temperature": 1 })),
        (c, serde_json::json!({ "reasoning_effort": "none" })),
        (c, serde_json::json!({ "response_format": { "type": "json_schema", "json_schema": { "name": "x", "schema": schema } } })),
    ]
    .into_iter()
    .map(|(dialect, mut body)| {
        body["model"] = "m".into();
        body["messages"] = said.clone();
        let body = serde_json::to_vec(&body).unwrap();
        (dialect, Request::Generate(decoded(dialect, &body)))
    })
    .collect();
    for (first, later) in [
        ("high", vec![]),
        ("low", vec!["high"]),
        ("high", vec!["disabled"]),
        ("high", vec!["disabled", "low"]),
    ] {
        asked.push((r, codex_thread(first, &later)));
    }
    let counts: Vec<_> = asked
        .iter()
        .filter_map(|(d, req)| match req {
            Request::Generate(g) => Some((*d, Request::CountTokens(g.clone()))),
            _ => None,
        })
        .collect();
    asked.extend(counts);
    asked.push((
        DialectId::OpenAiEmbeddings,
        Request::Embed(EmbedRequest::new("m", vec![EmbedInput::Text("Hi".into())])),
    ));

    let (mut copied, mut shared_on) = (0, 0);
    for e in models_that_differ() {
        for (ingress, app) in &asked {
            let what = || format!("{}/{} {ingress:?} {app:?}", e.provider.id(), e.model_id);
            let mut own = app.clone();
            let plan = prepare(&mut own, *ingress, &e);
            let held = Arc::new(app.clone());
            let mut sent = Arc::clone(&held);
            assert_eq!(prepare_shared(&mut sent, *ingress, &e), plan, "{}", what());
            assert_eq!(*held, *app, "{}", what());
            if plan.is_err() {
                continue;
            }
            assert_eq!(*sent, own, "{}", what());
            assert_eq!(Arc::ptr_eq(&held, &sent), own == *app, "{}", what());

            let fit = |req: &mut Arc<Request>| {
                fit_shared(req, |g| {
                    let fit = fit_responses(g, *ingress, &e, None);
                    (fit.cap.map(|c| c.cache_key()), fit.adapted, fit.left_out)
                })
            };
            let before = Arc::clone(&sent);
            let mut alone = Arc::new(own);
            assert_eq!(fit(&mut sent), fit(&mut alone), "{}", what());
            assert_eq!(sent, alone, "{}", what());
            assert_eq!(Arc::ptr_eq(&before, &sent), before == sent, "{}", what());
            assert_eq!(*held, *app, "{}", what());
            if Arc::ptr_eq(&held, &sent) {
                shared_on += 1;
            } else {
                copied += 1;
            }
        }
    }
    assert!(copied > 100 && shared_on > 100, "{copied} {shared_on}");
}

// How many items that change the effort are left, and the request's effort.
fn changes_and_effort(req: &Request) -> (usize, &str) {
    let Request::Generate(g) = req else {
        unreachable!()
    };
    let blocks = g.messages.iter().flat_map(|m| &m.blocks);
    (
        blocks.filter(|b| matches!(b, Block::Unknown(_))).count(),
        effort_of(req).map_or("", ReasoningEffort::as_wire),
    )
}

#[test]
fn an_effort_changed_in_the_conversation_is_fitted_to_the_model_that_answers() {
    const R: DialectId = DialectId::OpenAiResponses;
    let haiku = eff(&entry("anthropic", "claude-haiku-4-5"));
    let mut req = codex_thread("low", &["medium", "high"]);
    let plan = prepare(&mut req, R, &haiku).unwrap();
    assert_eq!(changes_and_effort(&req), (0, "high"));
    assert!(plan.adapted.is_empty() && plan.left_out.is_empty());

    let k3 = eff(&entry("moonshotai", "kimi-k3"));
    let mut req = codex_thread("low", &["xhigh"]);
    let plan = prepare(&mut req, R, &k3).unwrap();
    assert_eq!(changes_and_effort(&req), (0, "high"));
    assert_eq!(plan.adapted, ["reasoning.effort"]);
}

#[test]
fn openais_api_and_custom_providers_read_a_changed_effort_and_a_chatgpt_plan_gets_it_fitted() {
    const R: DialectId = DialectId::OpenAiResponses;
    let org = OrgProviders::new(vec![custom_provider("my-proxy", R)]);
    let mut custom = entry("my-proxy", "gpt-5");
    custom.custom = true;
    custom.overrides.efforts = Some(vec!["low".into(), "high".into()]);
    custom.overrides.reasoning = Some(true);
    let mut gpt5 = eff(&entry("openai", "gpt-5"));
    gpt5.dialect = R;
    for e in [&gpt5, &effective(&custom, &snapshot(), &org).unwrap()] {
        let mut req = codex_thread("low", &["max"]);
        let plan = prepare(&mut req, R, e).unwrap();
        assert_eq!(changes_and_effort(&req), (1, "low"), "as sent");
        assert!(plan.adapted.is_empty() && plan.left_out.is_empty());
    }

    // `gpt-5` lists no level above `high`.
    for (first, last, effort, adapted) in [
        ("low", "max", "high", &["reasoning.effort"][..]),
        ("xhigh", "low", "low", &[]),
    ] {
        let mut req = codex_thread(first, &["medium", last]);
        let mut plan = prepare(&mut req, R, &gpt5).unwrap();
        let Request::Generate(g) = &mut req else {
            unreachable!()
        };
        plan.apply_effort_changes(g, R, &gpt5).unwrap();
        assert_eq!(changes_and_effort(&req), (0, effort), "{first}, {last}");
        assert_eq!(plan.adapted, adapted, "{first}, {last}");
        assert!(plan.left_out.is_empty(), "{first}, {last}");
    }

    let mut req = codex_thread("low", &["turbo"]);
    let mut plan = prepare(&mut req, R, &gpt5).unwrap();
    let Request::Generate(g) = &mut req else {
        unreachable!()
    };
    let refused = plan.apply_effort_changes(g, R, &gpt5).unwrap_err();
    assert_eq!(refused.param, Some("reasoning.effort"));
}

// Codex in its persistent mode: the effort is `disabled`, or was changed to `later` one by one, beside
// what Codex itself writes for the mode.
fn persistent_codex(first: Option<&str>, later: &[&str]) -> serde_json::Value {
    let developer = |text: &str| {
        serde_json::json!({ "type": "message", "role": "developer",
            "content": [{ "type": "input_text", "text": text }] })
    };
    let mut input = vec![
        developer("<persistent_mode>\nKeep working on the task.\n</persistent_mode>"),
        serde_json::json!({ "role": "user", "content": "Hi" }),
        developer(
            "<developer_instructions>Use your time.</developer_instructions>\n\nThe task deadline is 2026-01-02T00:00:00Z.",
        ),
    ];
    for effort in later {
        input.push(serde_json::json!({ "type": "configuration_update", "reasoning": { "effort": effort } }));
        input.push(serde_json::json!({ "role": "user", "content": "Go on" }));
    }
    let mut body = serde_json::json!({
        "model": "m", "input": input, "reasoning": { "summary": "auto" },
        "tools": [{ "type": "namespace", "name": "clock", "description": "Time.", "tools": [
            { "type": "function", "name": "curr_time", "strict": false,
                "parameters": { "type": "object", "properties": {} } },
        ] }],
    });
    if let Some(first) = first {
        body["reasoning"]["effort"] = first.into();
    }
    body
}

fn from_codex(body: &serde_json::Value) -> GenerateRequest {
    decoded(
        DialectId::OpenAiResponses,
        &serde_json::to_vec(body).unwrap(),
    )
}

// Of a persistent thread, the forms Codex can send: from its start, and changed to in between.
fn persistent_threads() -> [serde_json::Value; 3] {
    [
        persistent_codex(Some("disabled"), &[]),
        persistent_codex(Some("low"), &["disabled"]),
        persistent_codex(Some("low"), &["disabled", "high", "disabled"]),
    ]
}

#[test]
fn codexs_persistent_mode_goes_to_every_model_without_an_effort_and_by_name() {
    const R: DialectId = DialectId::OpenAiResponses;
    let snapshot = snapshot();
    let plain = from_codex(&persistent_codex(None, &[]));
    let mut with_levels = std::collections::BTreeMap::new();
    for p in provider::PROVIDERS {
        let listed = snapshot.providers.get(p.id).into_iter();
        for id in listed.flat_map(|p| p.models.keys()) {
            let e = effective(&entry(p.id, id), &snapshot, &OrgProviders::default()).unwrap();
            let name = format!("{} {id}", p.id);
            let levels = effort_levels(&e, R);
            assert!(!levels.iter().any(|l| l == "disabled"), "{name}");
            for count in [false, true] {
                let request = |g: &GenerateRequest| match count {
                    true => Request::CountTokens(g.clone()),
                    false => Request::Generate(g.clone()),
                };
                // What this model does with the same request without an effort.
                let mut without = request(&plain);
                let Ok(expected) = prepare(&mut without, R, &e) else {
                    continue;
                };
                for thread in persistent_threads() {
                    let mut req = request(&from_codex(&thread));
                    let plan = prepare(&mut req, R, &e)
                        .unwrap_or_else(|why| panic!("{name}: {}", why.message));
                    let (Request::Generate(g) | Request::CountTokens(g)) = &req else {
                        unreachable!()
                    };
                    let effort = g.reasoning.as_ref().and_then(|r| r.effort.as_ref());
                    assert_eq!(effort, None, "{name}");
                    let blocks = g.messages.iter().flat_map(|m| &m.blocks);
                    let items = blocks.filter(|b| matches!(b, Block::Unknown(_)));
                    assert_eq!(items.count(), 0, "{name}: a change is left");
                    let named = |plan: &super::capability::Plan| {
                        let names = plan.left_out.iter();
                        names.filter(|n| *n == "reasoning.effort").count()
                    };
                    assert_eq!((named(&plan), named(&expected)), (1, 0), "{name}");
                    assert_eq!(plan.adapted, expected.adapted, "{name}");
                }
                if e.fields.efforts.iter().flatten().next().is_some() {
                    *with_levels.entry(e.dialect.to_string()).or_insert(0) += 1;
                }
            }
        }
    }
    // These refused the effort before. All five formats are among them.
    assert_eq!(with_levels.len(), 5, "{with_levels:?}");
    assert!(with_levels.values().all(|n| *n > 10), "{with_levels:?}");
}

#[test]
fn what_codex_writes_for_its_persistent_mode_reaches_a_model_of_every_format() {
    const R: DialectId = DialectId::OpenAiResponses;
    for (provider, model) in [
        ("openai", "gpt-6.3-astra"),
        ("anthropic", "claude-sonnet-4-6"),
        ("google", "gemini-4-neon"),
        ("moonshotai", "kimi-k3"),
        ("amazon-bedrock", "amazon.nova-pro-v1:0"),
    ] {
        let e = eff(&entry(provider, model));
        for thread in persistent_threads() {
            let mut req = Request::Generate(from_codex(&thread));
            prepare(&mut req, R, &e).unwrap();
            let mut ctx = kaeso_codecs::EgressCtx::new(&req)
                .with_provider(provider)
                .with_chat_profile(e.provider.chat())
                .with_responses_profile(e.provider.responses())
                .with_messages_profile(e.provider.messages())
                .with_gemini_profile(e.provider.gemini());
            let sent = kaeso_codecs::dispatch::encode_request(e.dialect, &req, &mut ctx)
                .unwrap_or_else(|why| panic!("{model}: {}", why.message));
            let sent = String::from_utf8(sent.body.to_vec()).unwrap();
            for kept in ["<persistent_mode>", "The task deadline is", "curr_time"] {
                assert!(sent.contains(kept), "{model}: {kept}: {sent}");
            }
            for gone in ["\"disabled\"", "configuration_update"] {
                assert!(!sent.contains(gone), "{model}: {gone}: {sent}");
            }
            if provider == "openai" {
                let sent: serde_json::Value = serde_json::from_str(&sent).unwrap();
                assert_eq!(sent["reasoning"], serde_json::json!({"summary": "auto"}));
            }
        }
    }
}

#[test]
fn an_effort_chosen_after_the_persistent_mode_counts_again() {
    const R: DialectId = DialectId::OpenAiResponses;
    let astra = eff(&entry("openai", "gpt-6.3-astra"));
    let k3 = eff(&entry("moonshotai", "kimi-k3"));
    let thread = |first| {
        Request::Generate(from_codex(&persistent_codex(
            Some(first),
            &["disabled", "high"],
        )))
    };

    // OpenAI's API reads the change to `high` itself.
    let mut req = thread("low");
    let mut plan = prepare(&mut req, R, &astra).unwrap();
    assert_eq!(changes_and_effort(&req), (1, "low"));
    assert!(plan.left_out.is_empty(), "{:?}", plan.left_out);
    // A ChatGPT plan gets it as the request's.
    let Request::Generate(g) = &mut req else {
        unreachable!()
    };
    plan.apply_effort_changes(g, R, &astra).unwrap();
    assert_eq!(changes_and_effort(&req), (0, "high"));
    assert!(plan.left_out.is_empty(), "{:?}", plan.left_out);

    let mut req = thread("disabled");
    prepare(&mut req, R, &astra).unwrap();
    assert_eq!(changes_and_effort(&req), (1, ""));

    for first in ["low", "disabled"] {
        let mut req = thread(first);
        let plan = prepare(&mut req, R, &k3).unwrap();
        assert_eq!(changes_and_effort(&req), (0, "high"), "{first}");
        assert!(plan.left_out.is_empty(), "{first}: {:?}", plan.left_out);
    }
}

#[test]
fn the_effort_disabled_stays_refused_in_other_formats_and_as_sent_to_a_custom_provider() {
    const R: DialectId = DialectId::OpenAiResponses;
    let astra = eff(&entry("openai", "gpt-6.3-astra"));
    let chat = serde_json::json!({
        "model": "m", "messages": [{ "role": "user", "content": "Hi" }],
        "reasoning_effort": "disabled",
    });
    let chat = decoded(DialectId::OpenAiChat, &serde_json::to_vec(&chat).unwrap());
    let refused = check(chat, DialectId::OpenAiChat, &astra).unwrap_err();
    assert!(
        refused.contains("`disabled` is not one of them"),
        "{refused}"
    );

    let org = OrgProviders::new(vec![custom_provider("my-proxy", R)]);
    let mut custom = entry("my-proxy", "gpt-6.3-astra");
    custom.custom = true;
    custom.overrides.efforts = Some(vec!["low".into(), "high".into()]);
    custom.overrides.reasoning = Some(true);
    let mut custom = effective(&custom, &snapshot(), &org).unwrap();
    let mut req = Request::Generate(from_codex(&persistent_codex(Some("low"), &["disabled"])));
    prepare(&mut req, R, &custom).unwrap();
    assert_eq!(changes_and_effort(&req), (1, "low"));
    let persistent = || from_codex(&persistent_codex(Some("disabled"), &[]));
    let refused = check(persistent(), R, &custom).unwrap_err();
    assert!(
        refused.contains("`disabled` is not one of them"),
        "{refused}"
    );
    custom.fields.efforts = Some(vec!["disabled".into()]);
    let mut req = Request::Generate(persistent());
    prepare(&mut req, R, &custom).unwrap();
    assert_eq!(changes_and_effort(&req), (0, "disabled"));
}

fn claude_code_system_effort(effort: &str) -> GenerateRequest {
    let mut g = with_effort(effort);
    let mut m = Message::new(Role::System, vec![Block::text("Stay brief.")]);
    m.extras = kaeso_kpp::Extras::new(kaeso_kpp::Origin::new(DialectId::AnthropicMessages));
    m.extras.fields.insert(
        "output_config".to_owned(),
        RawJson::from_serialize(&serde_json::json!({"effort": effort})).unwrap(),
    );
    g.messages.push(m);
    g
}

fn system_output_config(req: &Request) -> Option<serde_json::Value> {
    let Request::Generate(g) = req else { panic!() };
    g.messages[1]
        .extras
        .fields
        .get("output_config")
        .map(|v| v.to_value().unwrap())
}

#[test]
fn the_effort_of_a_mid_conversation_system_message_follows_the_requests() {
    use DialectId::AnthropicMessages as A;
    let flash = eff(&entry("alibaba", "qwen3.7-flash"));
    let (req, names) = left_out(claude_code_system_effort("high"), A, &flash);
    assert_eq!(
        names,
        ["output_config.effort", "messages[1].output_config.effort"]
    );
    assert_eq!(system_output_config(&req), None);

    let k3 = eff(&entry("moonshotai", "kimi-k3"));
    let mut req = Request::Generate(claude_code_system_effort("medium"));
    let plan = prepare(&mut req, A, &k3).unwrap();
    assert_eq!(plan.adapted, ["output_config.effort"]);
    assert_eq!(
        system_output_config(&req),
        Some(serde_json::json!({"effort": "low"}))
    );
    assert_eq!(effort_of(&req), Some(&ReasoningEffort::Low));

    let mut other = claude_code_system_effort("low");
    other.reasoning.as_mut().unwrap().effort = Some(ReasoningEffort::High);
    let mut req = Request::Generate(other);
    prepare(&mut req, A, &k3).unwrap();
    assert_eq!(
        system_output_config(&req),
        Some(serde_json::json!({"effort": "low"})),
        "a message effort that differs from the request's stays as sent"
    );
}

#[test]
fn adaptive_thinking_becomes_a_budget_on_a_claude_model_without_it() {
    use DialectId::AnthropicMessages as A;
    let haiku45 = eff(&entry("anthropic", "claude-haiku-4-5"));
    let mut req = Request::Generate(adaptive(Some("high")));
    let plan = prepare(&mut req, A, &haiku45).unwrap();
    assert_eq!(plan.adapted, ["thinking"]);
    assert_eq!(plan.left_out, ["output_config.effort"]);
    let Request::Generate(g) = &req else { panic!() };
    let r = g.reasoning.as_ref().unwrap();
    assert_eq!(
        (r.mode.clone(), r.effort.as_ref(), r.budget_tokens),
        (Some(ReasoningMode::Enabled), None, Some(24_576))
    );
    assert!(!r.extras.fields.contains_key("display"));

    let mut req = Request::Generate(adaptive(None));
    prepare(&mut req, A, &haiku45).unwrap();
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(g.reasoning.as_ref().unwrap().budget_tokens, Some(8_192));

    let mut req = Request::Generate(adaptive(Some("none")));
    prepare(&mut req, A, &haiku45).unwrap();
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(
        g.reasoning.as_ref().unwrap().mode,
        Some(ReasoningMode::Disabled)
    );

    let sonnet55 = eff(&entry("anthropic", "claude-sonnet-5-5"));
    let mut req = Request::Generate(adaptive(Some("high")));
    let plan = prepare(&mut req, A, &sonnet55).unwrap();
    assert!(
        plan.adapted.is_empty(),
        "a model with adaptive thinking keeps it"
    );
}

#[test]
fn a_thinking_budget_becomes_adaptive_thinking_on_a_claude_model_that_refuses_budgets() {
    use DialectId::{AnthropicMessages as A, Gemini as G};
    let reasoning = |req: &Request| {
        let (Request::Generate(g) | Request::CountTokens(g)) = req else {
            panic!()
        };
        let r = g.reasoning.clone().unwrap();
        (r.mode, r.effort, r.budget_tokens)
    };
    let adaptive = |effort| (Some(ReasoningMode::Adaptive), Some(effort), None);
    for (provider, model) in [
        ("anthropic", "claude-sonnet-5-5"),
        ("anthropic", "claude-opus-4-7"),
        ("anthropic", "claude-fable-5-2"),
        ("amazon-bedrock", "us.anthropic.claude-sonnet-5"),
    ] {
        let claude = eff(&entry(provider, model));
        for (budget, effort) in [
            (512, ReasoningEffort::Low),
            (1_024, ReasoningEffort::Low),
            (8_192, ReasoningEffort::Medium),
            (32_000, ReasoningEffort::High),
        ] {
            let mut req = Request::Generate(with_budget(budget, ReasoningMode::Enabled));
            let plan = prepare(&mut req, A, &claude).unwrap();
            assert_eq!(plan.adapted, ["thinking"], "{model} {budget}");
            assert!(plan.left_out.is_empty(), "{model} {budget}");
            assert_eq!(reasoning(&req), adaptive(effort), "{model} {budget}");
        }
    }

    let sonnet55 = eff(&entry("anthropic", "claude-sonnet-5-5"));
    let mut req = Request::Generate(with_budget(1_024, ReasoningMode::Enabled));
    let plan = prepare(&mut req, G, &sonnet55).unwrap();
    assert_eq!(plan.adapted, ["generationConfig.thinkingConfig"]);
    assert_eq!(reasoning(&req), adaptive(ReasoningEffort::Low));

    let mut req = Request::CountTokens(with_budget(8_192, ReasoningMode::Enabled));
    let plan = prepare(&mut req, A, &sonnet55).unwrap();
    assert_eq!(plan.adapted, ["thinking"], "counting tokens too");
    assert_eq!(reasoning(&req), adaptive(ReasoningEffort::Medium));

    let mut both = with_budget(1_024, ReasoningMode::Enabled);
    both.reasoning.as_mut().unwrap().effort = Some(ReasoningEffort::High);
    let mut req = Request::Generate(both);
    prepare(&mut req, A, &sonnet55).unwrap();
    assert_eq!(
        reasoning(&req),
        adaptive(ReasoningEffort::High),
        "an effort sent beside the budget wins"
    );

    let mut off = with_budget(1_024, ReasoningMode::Enabled);
    off.reasoning.as_mut().unwrap().effort = Some(ReasoningEffort::None);
    let mut req = Request::Generate(off);
    prepare(&mut req, A, &sonnet55).unwrap();
    assert_eq!(
        reasoning(&req),
        (
            Some(ReasoningMode::Disabled),
            Some(ReasoningEffort::None),
            None
        ),
        "an effort of `none` turns thinking off"
    );

    for mode in [ReasoningMode::Adaptive, ReasoningMode::Disabled] {
        let mut g = user(vec![Block::text("hi")]);
        let mut r = ReasoningConfig::default();
        r.mode = Some(mode.clone());
        g.reasoning = Some(r);
        let mut req = Request::Generate(g);
        let plan = prepare(&mut req, G, &sonnet55).unwrap();
        assert!(plan.adapted.is_empty(), "{mode:?} without a budget");
        assert_eq!(reasoning(&req).0, Some(mode));
    }

    let mut req = Request::Generate(with_budget(1_024, ReasoningMode::Disabled));
    let plan = prepare(&mut req, A, &sonnet55).unwrap();
    assert!(plan.adapted.is_empty(), "thinking off stays off");

    for (provider, model) in [
        ("anthropic", "claude-haiku-4-5"),
        ("anthropic", "claude-opus-4-6"),
        ("minimax", "MiniMax-M3"),
    ] {
        let keeps = eff(&entry(provider, model));
        let mut req = Request::Generate(with_budget(2_048, ReasoningMode::Enabled));
        let plan = prepare(&mut req, A, &keeps).unwrap();
        assert!(plan.adapted.is_empty(), "{model} keeps its budget");
        assert_eq!(
            reasoning(&req),
            (Some(ReasoningMode::Enabled), None, Some(2_048)),
            "{model}"
        );
    }
}

#[test]
fn an_effort_or_adaptive_thinking_a_model_cannot_take_is_left_out() {
    use DialectId::{AnthropicMessages as A, OpenAiResponses as R};
    let claude_code = || {
        let mut g = with_effort("high");
        let r = g.reasoning.as_mut().unwrap();
        r.mode = Some(ReasoningMode::Adaptive);
        r.extras.fields.insert(
            "display".to_owned(),
            RawJson::from_serialize("omitted").unwrap(),
        );
        g
    };
    let command_a = eff(&entry("cohere", "command-a-03-2025"));
    let (req, names) = left_out(claude_code(), A, &command_a);
    assert_eq!(names, ["output_config.effort", "thinking"]);
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(g.reasoning, None);

    let flash = eff(&entry("alibaba", "qwen3.7-flash"));
    let (req, names) = left_out(claude_code(), A, &flash);
    assert_eq!(names, ["output_config.effort"]);
    let Request::Generate(g) = &req else { panic!() };
    let r = g.reasoning.as_ref().unwrap();
    assert_eq!(
        (&r.mode, &r.effort),
        (&Some(ReasoningMode::Adaptive), &None)
    );

    let mut codex = with_effort("high");
    let r = codex.reasoning.as_mut().unwrap();
    r.summary = Some(kaeso_kpp::ReasoningSummary::Auto);
    r.include_encrypted = true;
    let gpt4o = eff(&entry("openai", "gpt-4o"));
    let (req, names) = left_out(codex, R, &gpt4o);
    assert_eq!(names, ["reasoning.effort"]);
    let Request::Generate(g) = &req else { panic!() };
    let r = g.reasoning.as_ref().unwrap();
    assert_eq!(r.summary, Some(kaeso_kpp::ReasoningSummary::Auto));
    assert!(r.include_encrypted);

    kept("none", R, &gpt4o);
    assert!(left_out(with_effort("none"), R, &gpt4o).1.is_empty());
    let (_, names) = left_out(user(vec![Block::text("hi")]), A, &command_a);
    assert!(names.is_empty());
    assert_eq!(
        check(with_budget(16_384, ReasoningMode::Enabled), A, &command_a).unwrap_err(),
        "The model `command-a-03-2025` does not support reasoning."
    );
}

// The request as the gateway sends it to the model's provider, and what it leaves out before.
fn sent_to(
    body: &serde_json::Value,
    ingress: DialectId,
    e: &Effective,
) -> Result<(serde_json::Value, Vec<String>), String> {
    let body = serde_json::to_vec(body).unwrap();
    let mut req = Request::Generate(decoded(ingress, &body));
    let mut plan = prepare(&mut req, ingress, e).map_err(|e| e.message)?;
    let p = &e.provider;
    let mut ctx = kaeso_codecs::EgressCtx::new(&req)
        .with_provider(p.id())
        .with_chat_profile(p.chat())
        .with_responses_profile(p.responses())
        .with_messages_profile(p.messages())
        .with_gemini_profile(p.gemini());
    if let Some(root) = p.api_root_for(e.dialect) {
        ctx = ctx.with_api_root(root);
    }
    // The project and the region come from the key.
    if (p.id(), e.dialect) == ("gemini-agent-platform", DialectId::AnthropicMessages) {
        ctx = ctx.with_base_path("/v1/projects/p/locations/global/publishers/anthropic/models");
    }
    let sent =
        kaeso_codecs::dispatch::encode_request(e.dialect, &req, &mut ctx).map_err(|e| e.message)?;
    plan.left_out.append(&mut ctx.left_out);
    let sent = serde_json::from_slice(&sent.body).unwrap();
    Ok((sent, plan.left_out))
}

fn bedrock_models_with_levels_over_converse() -> Vec<Effective> {
    let snapshot = snapshot();
    let bedrock = snapshot.providers.get("amazon-bedrock").unwrap();
    let models: Vec<Effective> = bedrock
        .models
        .keys()
        .map(|id| entry("amazon-bedrock", id))
        .filter_map(|e| effective(&e, &snapshot, &OrgProviders::default()))
        .filter(|e| e.dialect == DialectId::BedrockConverse)
        .filter(|e| e.fields.efforts.as_ref().is_some_and(|l| !l.is_empty()))
        .collect();
    assert!(models.len() > 5, "{}", models.len());
    models
}

#[test]
fn an_effort_is_left_out_for_every_model_that_answers_through_converse() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C, OpenAiResponses as R};
    let codex = |effort: &str| serde_json::json!({"model": "m", "input": "Hi", "reasoning": {"effort": effort, "summary": "auto"}});
    let chat = |effort: &str| serde_json::json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}], "reasoning_effort": effort});
    let claude = |fields: serde_json::Value| {
        let mut body = serde_json::json!({"model": "m", "max_tokens": 4000, "messages": [{"role": "user", "content": "Hi"}]});
        body.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        body
    };
    for e in bedrock_models_with_levels_over_converse() {
        let name = &e.model_id;
        let features = model_info(name, &e).features.unwrap();
        assert!(features.contains(&kaeso_kpp::ModelFeature::Reasoning));
        assert!(
            !features.contains(&kaeso_kpp::ModelFeature::ReasoningEffort),
            "{name} lists no effort on `/v1/models`"
        );
        let effort = claude(serde_json::json!({"output_config": {"effort": "high"}}));
        for (body, ingress, field) in [
            (codex("high"), R, "reasoning.effort"),
            (codex("xhigh"), R, "reasoning.effort"),
            (chat("low"), C, "reasoning_effort"),
            (effort, A, "output_config.effort"),
        ] {
            let (sent, left_out) = sent_to(&body, ingress, &e).unwrap();
            assert_eq!(left_out, [field], "{name}");
            assert!(
                sent.get("additionalModelRequestFields").is_none(),
                "{name}: {sent}"
            );
        }
        // They think only when a request asks them to, so nothing is left out of one that doesn't.
        let off = claude(serde_json::json!({"thinking": {"type": "disabled"}}));
        for (body, ingress) in [(codex("none"), R), (chat("none"), C), (off, A)] {
            let (_, left_out) = sent_to(&body, ingress, &e).unwrap();
            assert!(left_out.is_empty(), "{name}: {left_out:?}");
        }
        let budget = serde_json::json!({"thinking": {"type": "enabled", "budget_tokens": 2048}});
        let refused = sent_to(&claude(budget), A, &e).unwrap_err();
        assert!(refused.contains("reasoning settings"), "{name}: {refused}");
    }
}

#[test]
fn a_step_refuses_an_effort_converse_cant_take_when_a_later_one_takes_it() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C, OpenAiResponses as R};
    let asked = |ingress: DialectId, body: serde_json::Value| {
        decoded(ingress, &serde_json::to_vec(&body).unwrap())
    };
    let codex = |effort: &str| {
        asked(
            R,
            serde_json::json!({"model": "m", "input": "Hi", "reasoning": {"effort": effort}}),
        )
    };
    let chat = serde_json::json!({"model": "m", "messages": [{"role": "user", "content": "Hi"}], "reasoning_effort": "low"});
    let claude = serde_json::json!({
        "model": "m", "max_tokens": 4000, "messages": [{"role": "user", "content": "Hi"}],
        "output_config": {"effort": "high"},
    });
    for e in bedrock_models_with_levels_over_converse() {
        let name = &e.model_id;
        assert_eq!(effort_at(&e, R), EffortAt::Unwritten, "{name}");
        for (g, ingress, param) in [
            (codex("high"), R, "reasoning.effort"),
            (asked(C, chat.clone()), C, "reasoning_effort"),
            (asked(A, claude.clone()), A, "output_config.effort"),
        ] {
            for mut req in [
                Request::Generate(g.clone()),
                Request::CountTokens(g.clone()),
            ] {
                let refused = refuse_effort(&mut req, ingress, &e).unwrap_err();
                assert_eq!(refused.param, Some(param), "{name}");
                assert!(refused.message.contains(name), "{}", refused.message);
            }
        }
        let mut raised = codex_thread("none", &["high"]);
        let refused = refuse_effort(&mut raised, R, &e).unwrap_err();
        assert!(refused.message.contains("`high`"), "{}", refused.message);
        for mut req in [
            Request::Generate(codex("none")),
            Request::Generate(user(vec![Block::text("hi")])),
            codex_thread("high", &["none"]),
        ] {
            refuse_effort(&mut req, R, &e).unwrap();
        }
        // No model takes Codex's persistent mode, so no later one is worth the way.
        for (first, later) in [("disabled", None), ("high", Some("disabled"))] {
            let later: Vec<&str> = later.into_iter().collect();
            let mut req = codex_thread(first, &later);
            refuse_effort(&mut req, R, &e).unwrap();
            let plan = prepare(&mut req, R, &e).unwrap();
            assert_eq!(changes_and_effort(&req), (0, ""), "{name}");
            assert_eq!(plan.left_out, ["reasoning.effort"], "{name}");
        }
        let mut raised = codex_thread("disabled", &["high"]);
        refuse_effort(&mut raised, R, &e).unwrap_err();
    }
    // One of them behind another provider's format takes it, and a model without levels goes without.
    let sonnet = eff(&entry("amazon-bedrock", "us.anthropic.claude-sonnet-5"));
    let nova = eff(&entry("amazon-bedrock", "amazon.nova-pro-v1:0"));
    assert_eq!(effort_at(&sonnet, R), EffortAt::Taken);
    assert_eq!(effort_at(&nova, R), EffortAt::LeftOut);
    for e in [&sonnet, &nova] {
        refuse_effort(&mut Request::Generate(codex("high")), R, e).unwrap();
    }
    let body = serde_json::json!({"model": "m", "input": "Hi", "reasoning": {"effort": "high"}});
    let (sent, left_out) = sent_to(&body, R, &sonnet).unwrap();
    assert_eq!(sent["output_config"]["effort"], "high");
    assert!(left_out.is_empty(), "{left_out:?}");
}

// What Codex sends to every model, with the settings a person can add, by the names Kaeso gives them
// when it leaves one out.
fn codex_request(without: Option<&str>) -> serde_json::Value {
    let mut body = serde_json::json!({
        "model": "m", "input": "Hi", "stream": true, "store": false,
        "include": ["reasoning.encrypted_content"],
        "reasoning": {"effort": "high", "summary": "auto"}, "text": {"verbosity": "low"},
        "service_tier": "priority", "prompt_cache_key": "a-thread",
        "prompt_cache_options": {"ttl": "30m"},
        "access_programs": {"program": "example"}, "request_country": "DE",
    });
    if let Some(setting) = without {
        let (at, key) = match setting.split_once('.') {
            Some((object, key)) => (&mut body[object], key),
            None => (&mut body, setting),
        };
        at.as_object_mut().unwrap().remove(key).unwrap();
    }
    body
}

#[test]
fn every_model_kaeso_calls_takes_the_settings_codex_sends_or_goes_without_them_by_name() {
    use DialectId::{
        AnthropicMessages as A, BedrockConverse as B, Gemini as G, OpenAiChat as C,
        OpenAiResponses as R,
    };
    const EFFORT: &str = "reasoning.effort";
    let settings = [
        EFFORT,
        "text.verbosity",
        "service_tier",
        "prompt_cache_key",
        "prompt_cache_options",
        "access_programs",
        "request_country",
    ];
    let snapshot = snapshot();
    // For each format, the models it reaches, and those of them that get the effort.
    let mut counts = std::collections::BTreeMap::new();
    let mut wrong = Vec::new();
    for p in provider::PROVIDERS {
        let listed = snapshot.providers.get(p.id).into_iter();
        for (id, model) in listed.flat_map(|p| &p.models) {
            let e = effective(&entry(p.id, id), &snapshot, &OrgProviders::default()).unwrap();
            let writes_text = model
                .outputs()
                .is_some_and(|o| o.iter().any(|kind| kind == "text"));
            let generates = model.kind.as_deref() == Some("generation");
            // Codex sets no output limit, which the Messages API wants, and KPMR knows none.
            let no_limit = e.dialect == A && e.fields.output_limit.is_none();
            if !generates || !writes_text || no_limit || ![R, C, A, G, B].contains(&e.dialect) {
                continue;
            }
            let name = format!("{} {}", p.id, e.model_id);
            let sent = sent_to(&codex_request(None), R, &e);
            // OpenAI gets its own settings or a refusal, never a request without them.
            if (p.id, e.dialect) == ("openai", C) {
                let why = sent.unwrap_err();
                assert!(settings.iter().any(|s| why.contains(s)), "{name}: {why}");
                continue;
            }
            let (sent, left_out) = match sent {
                Ok(sent) => sent,
                Err(why) => {
                    wrong.push(format!("{name}: {why}"));
                    continue;
                }
            };
            for setting in settings {
                // A setting the model doesn't get makes no difference to what is sent.
                let (without, _) = sent_to(&codex_request(Some(setting)), R, &e).unwrap();
                let gone = without == sent;
                // Formats without a cache key drop it without a word, as they do other cache hints.
                let hint = setting == "prompt_cache_key" && [A, G, B].contains(&e.dialect);
                let named = left_out.iter().any(|l| l == setting);
                if (hint && !gone) || named != (gone && !hint) {
                    wrong.push(format!("{name}: {setting}, gone: {gone}, named: {named}"));
                }
            }
            let gets_effort = !left_out.iter().any(|l| l == EFFORT);
            let lists_levels = e.fields.reasoning == Some(true)
                && e.fields.efforts.as_ref().is_some_and(|l| !l.is_empty());
            if lists_levels && gets_effort == (e.dialect == B) {
                wrong.push(format!("{name}: gets its effort: {gets_effort}"));
            }
            let said = effort_at(&e, R);
            if (said == EffortAt::Taken) != gets_effort
                || (said == EffortAt::Unwritten) != (lists_levels && e.dialect == B)
            {
                wrong.push(format!("{name}: {said:?}, gets its effort: {gets_effort}"));
            }
            let count = counts.entry(e.dialect.to_string()).or_insert((0, 0));
            count.0 += 1;
            count.1 += usize::from(gets_effort);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // About half of what the catalogue holds today, so that a format that falls out is noticed.
    for (dialect, models, with_effort) in [
        (R, 70, 50),
        (C, 1400, 700),
        (A, 90, 70),
        (G, 24, 15),
        (B, 33, 0),
    ] {
        let count = counts.get(&dialect.to_string()).copied().unwrap_or((0, 0));
        assert!(
            count.0 >= models && count.1 >= with_effort,
            "{dialect}: {count:?} of at least {models} and {with_effort}"
        );
    }
}

#[test]
fn an_anthropic_end_user_id_longer_than_the_provider_takes_is_hashed() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C};
    let long = format!(
        r#"{{"device_id":"{}","account_uuid":"","session_id":"0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"}}"#,
        "a".repeat(64)
    );
    assert_eq!(long.len(), 150);
    let sent = |user: &str, ingress: DialectId, e: &Effective| {
        let mut g = user_request();
        g.user = Some(user.to_owned());
        let mut req = Request::Generate(g);
        let plan = prepare(&mut req, ingress, e).unwrap();
        let Request::Generate(g) = req else { panic!() };
        (g.user.unwrap(), plan.adapted)
    };
    let gpt = eff(&entry("openai", "gpt-4o"));
    let (user, adapted) = sent(&long, A, &gpt);
    assert_eq!(adapted, ["metadata.user_id"]);
    assert_eq!(user.len(), 64);
    assert!(user.chars().all(|c| c.is_ascii_hexdigit()), "{user}");
    assert_eq!(sent(&long, A, &gpt).0, user, "the same id hashes the same");
    let fits = "u".repeat(128);
    assert_eq!(sent(&fits, A, &gpt), (fits.clone(), Vec::new()));
    assert_eq!(sent(&long, C, &gpt), (long.clone(), Vec::new()));
    let haiku = eff(&entry("anthropic", "claude-haiku-4-5"));
    assert_eq!(sent(&long, A, &haiku), (long.clone(), Vec::new()));
}

#[test]
fn an_output_limit_above_the_models_is_lowered_when_the_request_crosses_formats() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C, OpenAiResponses as R};
    let command_a = eff(&entry("cohere", "command-a-03-2025"));
    assert_eq!(command_a.fields.output_limit, Some(8192));
    let asked = |n: u32, ingress: DialectId| {
        let mut g = user_request();
        g.sampling.max_output_tokens = Some(n);
        let mut req = Request::Generate(g);
        let plan = prepare(&mut req, ingress, &command_a).unwrap();
        let Request::Generate(g) = req else { panic!() };
        (g.sampling.max_output_tokens, plan.adapted)
    };
    assert_eq!(
        asked(32_000, A),
        (Some(8192), vec!["max_tokens".to_owned()])
    );
    assert_eq!(
        asked(32_000, R),
        (Some(8192), vec!["max_output_tokens".to_owned()])
    );
    assert_eq!(asked(4_000, A), (Some(4000), Vec::new()));
    assert_eq!(asked(32_000, C), (Some(32_000), Vec::new()));
}

fn user_request() -> GenerateRequest {
    user(vec![Block::text("hi")])
}

fn with_budget(budget: u32, mode: ReasoningMode) -> GenerateRequest {
    let mut g = user(vec![Block::text("hi")]);
    let mut r = ReasoningConfig::default();
    r.mode = Some(mode);
    r.budget_tokens = Some(budget);
    g.reasoning = Some(r);
    g
}

#[test]
fn a_thinking_budget_that_becomes_an_effort_the_model_lacks_is_refused() {
    let small = eff(&entry("mistral", "mistral-small-latest"));
    let a = DialectId::AnthropicMessages;
    assert_eq!(
        check(with_budget(2_048, ReasoningMode::Enabled), a, &small).unwrap_err(),
        "A `budget_tokens` of 2048 means `low`; `mistral-small-latest` needs at least 16384."
    );
    let mut req = Request::Generate(with_budget(2_048, ReasoningMode::Enabled));
    assert_eq!(
        prepare(&mut req, a, &small).unwrap_err().param,
        Some("thinking.budget_tokens")
    );
    assert!(check(with_budget(16_384, ReasoningMode::Enabled), a, &small).is_ok());
    assert!(check(with_budget(2_048, ReasoningMode::Disabled), a, &small).is_ok());
    let gpt5 = eff(&entry("openai", "gpt-5"));
    assert!(check(with_budget(2_048, ReasoningMode::Enabled), a, &gpt5).is_ok());
    let haiku = eff(&entry("anthropic", "claude-haiku-4-5"));
    assert!(check(with_budget(2_048, ReasoningMode::Enabled), a, &haiku).is_ok());
    let with_efforts = |efforts: &[&str]| {
        let mut e = entry("openai", "gpt-5");
        e.overrides.efforts = Some(efforts.iter().map(|&l| l.to_owned()).collect());
        eff(&e)
    };
    assert_eq!(
        check(
            with_budget(20_000, ReasoningMode::Enabled),
            a,
            &with_efforts(&["low"])
        )
        .unwrap_err(),
        "A `budget_tokens` of 20000 means `high`; `gpt-5` needs less than 4096."
    );
    assert_eq!(
        check(
            with_budget(2_048, ReasoningMode::Enabled),
            a,
            &with_efforts(&["none"])
        )
        .unwrap_err(),
        "A `budget_tokens` of 2048 means `low`; `gpt-5` needs `thinking` off."
    );
    assert!(
        check(
            with_budget(8_000, ReasoningMode::Enabled),
            a,
            &with_efforts(&["low", "high"])
        )
        .unwrap_err()
        .ends_with("needs at least 16384.")
    );
}

#[test]
fn mistral_models_speak_chat_completions_and_mistral_embed_embeds() {
    let small = eff(&entry("mistral", "mistral-small-latest"));
    assert_eq!(small.dialect, DialectId::OpenAiChat);
    assert_eq!(small.provider.chat().provider, "Mistral");
    assert!(!small.is_embeddings());
    let embed = eff(&entry("mistral", "mistral-embed"));
    assert_eq!(embed.dialect, DialectId::OpenAiEmbeddings);
    assert!(embed.is_embeddings());
    assert_eq!(
        effort_levels(&small, DialectId::AnthropicMessages),
        ["none", "high"]
    );
    kept("high", DialectId::AnthropicMessages, &small);
    kept("none", DialectId::OpenAiResponses, &small);
    assert_eq!(
        nearest("medium", DialectId::AnthropicMessages, &small).0,
        Some(ReasoningEffort::High)
    );
}

#[test]
fn vercel_models_speak_chat_completions_and_the_ones_kpmr_marks_as_embeddings_embed() {
    let free = eff(&entry("vercel", "nvidia/nemotron-3.5-lightning-free"));
    assert_eq!(free.dialect, DialectId::OpenAiChat);
    assert_eq!(free.provider.chat().provider, "Vercel");
    assert_eq!(
        (free.fields.input_price, free.fields.context_limit),
        (Some(dec!(0)), Some(1_000_000))
    );
    let embed = eff(&entry("vercel", "google/gemini-embedding-001"));
    assert_eq!(embed.dialect, DialectId::OpenAiEmbeddings);
    assert!(embed.is_embeddings());
    let mut sent_as = entry("vercel", "nvidia/nemotron-3.5-lightning-free");
    sent_as.overrides.egress_dialect = Some(DialectId::AnthropicMessages);
    assert_eq!(eff(&sent_as).dialect, DialectId::AnthropicMessages);

    let ids = crate::provider::known_ids();
    let feed = catalogue(
        r#"{"anthropic":{"id":"anthropic","models":{"x-embed":{"id":"x-embed","kind":"embedding"}}},
        "openai":{"id":"openai","models":{"y-embed":{"id":"y-embed","kind":"embedding"}}}}"#,
    );
    let parsed = kpmr::parse(&feed, &ids).unwrap();
    let dialect = |provider: &str, model: &str| {
        effective(
            &entry(provider, model),
            &parsed.catalogue,
            &OrgProviders::default(),
        )
        .unwrap()
        .dialect
    };
    assert_eq!(dialect("openai", "y-embed"), DialectId::OpenAiEmbeddings);
    assert_eq!(dialect("anthropic", "x-embed"), DialectId::OpenAiEmbeddings);
}

#[test]
fn rerank_models_rerank_in_their_providers_format_and_nothing_else() {
    let ids = crate::provider::known_ids();
    let feed = catalogue(
        r#"{"cohere":{"id":"cohere","models":{"rerank-v5.0-fast":{"id":"rerank-v5.0-fast","kind":"reranking",
            "modalities":{"input":["text"],"output":["text"]},
            "pricing":{"unit":"usd_per_million_tokens","input":"0.02","output":"0"}}}},
        "nvidia":{"id":"nvidia","models":{"nvidia/rerank-qa-mistral-4b":{"id":"nvidia/rerank-qa-mistral-4b","kind":"reranking",
            "modalities":{"input":["text"],"output":["text"]}}}}}"#,
    );
    let parsed = kpmr::parse(&feed, &ids).unwrap();
    let eff = |provider: &str, model: &str| {
        effective(
            &entry(provider, model),
            &parsed.catalogue,
            &OrgProviders::default(),
        )
        .unwrap()
    };
    let fast = eff("cohere", "rerank-v5.0-fast");
    assert_eq!(fast.dialect, DialectId::CohereRerank);
    assert!(fast.is_rerank() && !fast.is_embeddings());
    assert_eq!(fast.fields.input_price, Some(dec!(0.02)));
    let docs = vec![kaeso_kpp::RerankDocument::new("a")];
    let mut rerank = Request::Rerank(kaeso_kpp::RerankRequest::new("m", "q", docs.clone()));
    let plan = prepare(&mut rerank, DialectId::CohereRerank, &fast).unwrap();
    assert_eq!(plan.dialect, DialectId::CohereRerank);
    assert_eq!(
        fast.provider.rerank().map(|r| r.from_root),
        Some(true),
        "Cohere's Rerank API sits at the root of its host"
    );
    for ingress in [DialectId::OpenAiChat, DialectId::AnthropicMessages] {
        let mut chat = Request::Generate(user(vec![Block::text("hi")]));
        let u = prepare(&mut chat, ingress, &fast).unwrap_err();
        assert_eq!(
            u.message,
            "The model `rerank-v5.0-fast` is a rerank model; send it to `/v1/rerank`."
        );
    }
    let mut embed = Request::Embed(EmbedRequest::new("m", vec![EmbedInput::Text("x".into())]));
    let u = prepare(&mut embed, DialectId::OpenAiEmbeddings, &fast).unwrap_err();
    assert_eq!(u.capability, "rerank");

    // NVIDIA's rerankers have an API of their own that Kaeso doesn't call yet.
    let nvidia = eff("nvidia", "nvidia/rerank-qa-mistral-4b");
    assert!(nvidia.is_rerank());
    let u = prepare(&mut rerank, DialectId::CohereRerank, &nvidia).unwrap_err();
    assert_eq!(
        u.message,
        "Kaeso calls no rerank models on NVIDIA, so `nvidia/rerank-qa-mistral-4b` can't rerank documents."
    );
    let command = eff_of("cohere", "command-a-03-2025");
    let u = prepare(&mut rerank, DialectId::CohereRerank, &command).unwrap_err();
    assert_eq!(
        u.message,
        "The model `command-a-03-2025` is a generation model; it cannot rerank documents."
    );
    let embedder = eff_of("mistral", "mistral-embed");
    let u = prepare(&mut rerank, DialectId::CohereRerank, &embedder).unwrap_err();
    assert_eq!(
        u.message,
        "The model `mistral-embed` is an embeddings model; it cannot rerank documents."
    );
}

fn estimate_of(count: &Request) -> Option<u64> {
    let Request::CountTokens(g) = count else {
        return None;
    };
    crate::estimate::input_tokens(g)
}

fn eff_of(provider: &str, model: &str) -> Effective {
    eff(&entry(provider, model))
}

fn audio() -> Block {
    Block::audio(kaeso_kpp::Source::bytes("audio/wav", b"RIFF".to_vec()))
}

fn refused_with(req: GenerateRequest, ingress: DialectId, eff: &Effective) -> String {
    prepare(&mut Request::Generate(req), ingress, eff)
        .unwrap_err()
        .message
}

fn decoded(dialect: DialectId, body: &[u8]) -> GenerateRequest {
    let Request::Generate(g) = kaeso_codecs::dispatch::decode_request(
        dialect,
        kaeso_kpp::RequestKind::Generate,
        body,
        &kaeso_codecs::HeaderList::new(),
    )
    .unwrap() else {
        panic!("not a generation")
    };
    g
}

#[test]
fn transcription_models_refuse_requests_without_audio_in_every_format() {
    for (provider, model) in [
        ("xai", "grok-voice-transcribe-2.0"),
        ("openai", "whisper-1"),
        ("openai", "gpt-4o-transcribe"),
        ("mistral", "voxtral-small-transcribe-3-0"),
    ] {
        let voice = eff_of(provider, model);
        assert!(voice.transcribes_only, "{model}");
        for ingress in [
            DialectId::OpenAiChat,
            DialectId::OpenAiResponses,
            DialectId::AnthropicMessages,
            DialectId::Gemini,
        ] {
            let mut chat = Request::Generate(user(vec![Block::text("hi")]));
            let u = prepare(&mut chat, ingress, &voice).unwrap_err();
            assert_eq!(
                u.message,
                format!(
                    "The model `{model}` is a transcription model; send it to `/v1/audio/transcriptions`."
                ),
                "{model} from {ingress:?}"
            );
            assert_eq!(u.param, Some("model"));
        }
    }
}

#[test]
fn transcription_models_still_transcribe() {
    let voice = eff_of("openai", "whisper-1");
    let mut transcribe = Request::Transcription(kaeso_kpp::TranscriptionRequest::new(
        "whisper-1",
        kaeso_kpp::TranscriptionOperation::Transcribe,
        kaeso_kpp::AudioInput::new(kaeso_kpp::Source::Url(
            "https://example.com/memo.wav".into(),
        )),
    ));
    prepare(&mut transcribe, DialectId::OpenAiTranscriptions, &voice)
        .unwrap_or_else(|u| panic!("whisper-1 transcribes: {}", u.message));
}

#[test]
fn a_generation_with_audio_reaches_transcription_models_in_formats_that_carry_audio() {
    for (provider, model, ingress) in [
        (
            "mistral",
            "voxtral-small-transcribe-3-0",
            DialectId::OpenAiChat,
        ),
        ("google", "gemini-3.5-transcribe", DialectId::Gemini),
        ("alibaba", "qwen3-asr-flash", DialectId::OpenAiChat),
        ("nvidia", "openai/whisper-large-v3", DialectId::OpenAiChat),
    ] {
        let voice = eff_of(provider, model);
        assert!(voice.transcribes_only, "{model}");
        let mut listen = Request::Generate(user(vec![Block::text("What is said?"), audio()]));
        prepare(&mut listen, ingress, &voice)
            .unwrap_or_else(|u| panic!("{model} with audio: {}", u.message));
    }
}

#[test]
fn a_format_without_audio_points_to_the_transcription_endpoint_even_with_audio() {
    for (provider, model) in [
        ("openai", "whisper-1"),
        ("xai", "grok-voice-transcribe-2.0"),
        ("elevenlabs", "scribe_v2"),
        ("deepgram", "nova-3"),
    ] {
        let voice = eff_of(provider, model);
        for blocks in [
            vec![Block::text("hi")],
            vec![Block::text("What is said?"), audio()],
        ] {
            assert_eq!(
                refused_with(user(blocks), DialectId::OpenAiChat, &voice),
                format!(
                    "The model `{model}` is a transcription model; send it to `/v1/audio/transcriptions`."
                ),
                "{model}"
            );
        }
    }
}

#[test]
fn transcription_models_refuse_token_counts() {
    for (provider, model, ingress, message) in [
        (
            "openai",
            "whisper-1",
            DialectId::AnthropicMessages,
            "The model `whisper-1` is a transcription model; send it to `/v1/audio/transcriptions`.",
        ),
        (
            "google",
            "gemini-3.5-transcribe",
            DialectId::Gemini,
            "The model `gemini-3.5-transcribe` is a transcription model; send it to `/v1/audio/transcriptions`.",
        ),
        (
            "nvidia",
            "openai/whisper-large-v3",
            DialectId::OpenAiChat,
            "The model `openai/whisper-large-v3` cannot count tokens.",
        ),
    ] {
        let mut count = Request::CountTokens(user(vec![audio()]));
        let u = prepare(&mut count, ingress, &eff_of(provider, model)).unwrap_err();
        assert_eq!(u.message, message);
    }
}

#[test]
fn a_model_that_takes_only_audio_and_returns_text_transcribes_only() {
    assert!(!eff_of("openai", "gpt-4o").transcribes_only);
    let mut custom = entry("openai", "ears-1");
    custom.custom = true;
    custom.overrides.input_modalities = Some(vec!["audio".into()]);
    custom.overrides.output_modalities = Some(vec!["text".into()]);
    assert!(eff(&custom).transcribes_only);
    custom.overrides.input_modalities = Some(vec!["audio".into(), "text".into()]);
    assert!(!eff(&custom).transcribes_only);
    custom.overrides.input_modalities = Some(vec!["audio".into()]);
    custom.overrides.output_modalities = Some(vec!["audio".into()]);
    assert!(
        !eff(&custom).transcribes_only,
        "speech to speech is no transcription"
    );
}

#[test]
fn apps_calling_a_transcription_model_at_its_own_endpoint_are_told_to_send_audio() {
    let gemini = eff_of("google", "gemini-3.5-transcribe");
    assert_eq!(
        refused_with(user(vec![Block::text("hi")]), DialectId::Gemini, &gemini),
        "The model `gemini-3.5-transcribe` only transcribes; send it audio."
    );
    let qwen = eff_of("alibaba", "qwen3-asr-flash");
    assert_eq!(
        refused_with(user(vec![Block::text("hi")]), DialectId::OpenAiChat, &qwen),
        "The model `qwen3-asr-flash` only transcribes; send it audio."
    );
}

#[test]
fn providers_without_a_transcription_endpoint_are_not_pointed_to_one() {
    for (provider, model) in [
        ("nvidia", "openai/whisper-large-v3"),
        ("stepfun-ai", "stepaudio-2.5-asr"),
    ] {
        let voice = eff_of(provider, model);
        assert!(voice.provider.transcriptions(model).is_none(), "{model}");
        assert_eq!(
            refused_with(user(vec![Block::text("hi")]), DialectId::OpenAiChat, &voice),
            format!("The model `{model}` only transcribes; send it audio.")
        );
    }
}

#[test]
fn a_code_execution_result_is_no_audio() {
    let g = decoded(
        DialectId::Gemini,
        br#"{"contents":[{"role":"user","parts":[{"text":"Run it."}]},{"role":"model","parts":[{"codeExecutionResult":{"outcome":"OUTCOME_OK","output":"4"}}]},{"role":"user","parts":[{"text":"And now?"}]}]}"#,
    );
    assert!(
        g.all_blocks()
            .any(|b| matches!(b, kaeso_kpp::Block::Unknown(_))),
        "the result stays an unknown part"
    );
    assert_eq!(
        refused_with(
            g,
            DialectId::Gemini,
            &eff_of("google", "gemini-3.5-transcribe")
        ),
        "The model `gemini-3.5-transcribe` only transcribes; send it audio."
    );
}

#[test]
fn qwen_clouds_own_audio_part_reaches_its_asr_model() {
    let g = decoded(
        DialectId::OpenAiChat,
        br#"{"model":"qwen3-asr-flash","messages":[{"role":"user","content":[{"type":"input_audio","input_audio":{"data":"https://example.com/memo.mp3"}}]}]}"#,
    );
    assert!(
        g.all_blocks()
            .any(|b| matches!(b, kaeso_kpp::Block::Unknown(_))),
        "QwenCloud's `input_audio` without `format` is an unknown part"
    );
    prepare(
        &mut Request::Generate(g),
        DialectId::OpenAiChat,
        &eff_of("alibaba", "qwen3-asr-flash"),
    )
    .unwrap_or_else(|u| panic!("QwenCloud's own audio part: {}", u.message));
}

#[test]
fn cohere_models_speak_chat_completions_and_think_at_none_or_high() {
    let command = eff(&entry("cohere", "command-a-03-2025"));
    assert_eq!(command.dialect, DialectId::OpenAiChat);
    assert_eq!(command.provider.chat().provider, "Cohere");
    assert!(!command.is_embeddings());
    assert_eq!(
        (
            command.fields.input_price,
            command.fields.output_price,
            command.fields.context_limit
        ),
        (Some(dec!(2.5)), Some(dec!(10)), Some(256_000))
    );
    let reasoning = eff(&entry("cohere", "command-a-reasoning-08-2025"));
    assert_eq!(
        effort_levels(&reasoning, DialectId::AnthropicMessages),
        ["none", "high"]
    );
    kept("high", DialectId::OpenAiChat, &reasoning);
    kept("none", DialectId::OpenAiResponses, &reasoning);
    assert_eq!(
        nearest("medium", DialectId::OpenAiChat, &reasoning).0,
        Some(ReasoningEffort::High)
    );
}

#[test]
fn kimi_k3_models_think_at_the_effort_levels_moonshot_documents() {
    for model in ["kimi-k3", "kimi-k3.1-pro", "kimi-k3.1-pro-highspeed"] {
        let k3 = eff(&entry("moonshotai", model));
        assert_eq!(k3.dialect, DialectId::OpenAiChat, "{model}");
        assert_eq!(k3.provider.chat().provider, "Moonshot");
        assert_eq!(
            effort_levels(&k3, DialectId::OpenAiChat),
            ["low", "high", "max"],
            "{model}"
        );
        kept("low", DialectId::AnthropicMessages, &k3);
        kept("max", DialectId::OpenAiResponses, &k3);
        assert_eq!(
            nearest("medium", DialectId::OpenAiChat, &k3).0,
            Some(ReasoningEffort::Low),
            "{model}"
        );
        assert_eq!(
            adapted(with_effort("none"), DialectId::OpenAiChat, &k3).0,
            Some(ReasoningEffort::Low)
        );
    }
    let k26 = eff(&entry("moonshotai", "kimi-k2.6"));
    kept("none", DialectId::OpenAiChat, &k26);
    assert_eq!(
        effort_left_out("high", DialectId::OpenAiChat, &k26),
        ["reasoning_effort"]
    );
}

#[test]
fn duties_fill_what_kpp_cannot_know() {
    let haiku = eff(&entry("anthropic", "claude-haiku-4-5"));
    let mut req = Request::Generate(user(vec![Block::text("hi")]));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &haiku).unwrap();
    assert_eq!(plan.dialect, DialectId::AnthropicMessages);
    assert_eq!(plan.adaptive_thinking, Some(false));
    assert_eq!(plan.thinking_binding, None);
    for model in [
        "claude-fable-5-1",
        "claude-opus-5-5",
        "claude-sonnet-5-5",
        "claude-haiku-5-5",
    ] {
        let checks = eff(&entry("anthropic", model));
        let mut req = Request::Generate(user(vec![Block::text("hi")]));
        let plan = prepare(&mut req, DialectId::OpenAiChat, &checks).unwrap();
        assert_eq!(plan.thinking_binding, Some(true), "{model}");
    }
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(g.sampling.max_output_tokens, Some(64_000));
    let mut own = user(vec![Block::text("hi")]);
    own.sampling.max_output_tokens = Some(100);
    let mut req = Request::Generate(own);
    prepare(&mut req, DialectId::OpenAiChat, &haiku).unwrap();
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(g.sampling.max_output_tokens, Some(100));
    let gpt = eff(&entry("openai", "gpt-4o"));
    let mut req = Request::Generate(user(vec![Block::text("hi")]));
    let plan = prepare(&mut req, DialectId::AnthropicMessages, &gpt).unwrap();
    assert_eq!(
        plan,
        super::capability::Plan {
            dialect: DialectId::OpenAiResponses,
            adaptive_thinking: None,
            thinking_binding: None,
            reasoning: Some(false),
            xhigh_effort: false,
            left_out: Vec::new(),
            adapted: Vec::new(),
            estimates_count: false,
        }
    );
    for (model, takes) in [("gemini-4-neon", true), ("gemini-3.5-flash", false)] {
        let gemini = eff(&entry("google", model));
        let mut req = Request::Generate(user(vec![Block::text("hi")]));
        let plan = prepare(&mut req, DialectId::OpenAiChat, &gemini).unwrap();
        assert_eq!(plan.xhigh_effort, takes, "{model}");
    }
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(g.sampling.max_output_tokens, None);
    let mut chat_entry = entry("openai", "gpt-4o");
    chat_entry.overrides.egress_dialect = Some(DialectId::OpenAiChat);
    let mut req = Request::CountTokens(user(vec![Block::text("hi")]));
    assert_eq!(
        prepare(&mut req, DialectId::OpenAiChat, &eff(&chat_entry))
            .unwrap()
            .dialect,
        DialectId::OpenAiResponses
    );
    let info = model_info("claude-haiku-4-5", &haiku);
    assert_eq!(
        info.display_name.as_deref(),
        Some("Claude Haiku 4.5 (latest)")
    );
    assert_eq!(info.created_at, Some(1_760_486_400));
    assert_eq!(info.owned_by.as_deref(), Some("anthropic"));
    assert_eq!(info.max_output_tokens, Some(64_000));
    assert_eq!(info.context_window, Some(200_000));
    assert_eq!(
        info.input_modalities.as_deref(),
        Some(&["text".to_owned(), "image".to_owned(), "pdf".to_owned()][..])
    );
    assert_eq!(
        info.output_modalities.as_deref(),
        Some(&["text".to_owned()][..])
    );
    let features = info.features.unwrap();
    assert!(
        features.contains(&kaeso_kpp::ModelFeature::Tools),
        "{features:?}"
    );
    assert!(
        features.contains(&kaeso_kpp::ModelFeature::Reasoning),
        "{features:?}"
    );
    let prices = info.prices.unwrap();
    assert_eq!(
        (prices.input.as_deref(), prices.output.as_deref()),
        (Some("1"), Some("5"))
    );
    assert_eq!(prices.cache_read.as_deref(), Some("0.1"));
    let embed = model_info(
        "text-embedding-3-small",
        &eff(&entry("openai", "text-embedding-3-small")),
    );
    assert_eq!(
        embed.output_modalities.as_deref(),
        Some(&["embeddings".to_owned()][..]),
        "an embeddings model makes no text"
    );
    let grok = model_info("grok-4.7", &eff(&entry("xai", "grok-4.7")));
    assert!(
        grok.features
            .unwrap()
            .contains(&kaeso_kpp::ModelFeature::ReasoningEffort),
        "grok-4.7 lists effort levels"
    );
    // OpenRouter's own list, asked with `?output_modalities=all`, names these outputs so.
    let recorded: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../kaeso-codecs/fixtures/openai_chat/providers/openrouter/models/list-recorded-output-modalities.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let theirs: Vec<&str> = recorded["data"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["architecture"]["output_modalities"].as_array().unwrap())
        .filter_map(serde_json::Value::as_str)
        .collect();
    for (provider, model, makes) in [
        ("openai", "text-embedding-3-small", "embeddings"),
        ("cohere", "rerank-v5.0-fast", "rerank"),
        ("cloudflare-ai-gateway", "@cf/cloudflare/clef", "decisions"),
    ] {
        assert!(theirs.contains(&makes), "{makes} against {theirs:?}");
        let outputs = model_info(model, &eff(&entry(provider, model)))
            .output_modalities
            .unwrap();
        assert_eq!(outputs, [makes], "{model}");
    }
    let mut no_levels = eff(&entry("xai", "grok-4.7"));
    no_levels.fields.efforts = None;
    let features = model_info("grok-4.7", &no_levels).features.unwrap();
    assert!(features.contains(&kaeso_kpp::ModelFeature::Reasoning));
    assert!(
        !features.contains(&kaeso_kpp::ModelFeature::ReasoningEffort),
        "a reasoning model without effort levels lists no `reasoning_effort`"
    );
    let mut unknown = haiku.clone();
    unknown.fields = crate::catalogue::Fields::default();
    let bare = model_info("m", &unknown);
    assert_eq!(
        (bare.features, bare.prices, bare.input_modalities),
        (None, None, None)
    );
}

#[test]
fn a_provider_without_token_counting_gets_kaesos_estimate_of_count_requests() {
    let mut e = eff(&entry("openai", "gpt-4o"));
    e.provider = ProviderRef::BuiltIn(Box::leak(Box::new(provider::Provider {
        count_tokens: None,
        ..e.provider.built_in().unwrap().clone()
    })));
    for ingress in [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
        DialectId::Gemini,
    ] {
        let mut count = Request::CountTokens(user(vec![Block::text("Hello, world!")]));
        let plan = prepare(&mut count, ingress, &e).unwrap();
        assert!(plan.estimates_count, "{ingress}");
        assert_eq!(estimate_of(&count), Some(10), "{ingress}");
        assert!(
            plan.adapted.iter().any(|a| a == "count_estimated"),
            "{ingress}"
        );
        let mut generate = Request::Generate(user(vec![Block::text("hi")]));
        let plan = prepare(&mut generate, ingress, &e).unwrap();
        assert!(!plan.estimates_count);
        // The request is checked as the model would take it first.
        let mut audio = Request::CountTokens(user(vec![Block::audio(Source::Url(
            "https://example.com/a.mp3".into(),
        ))]));
        let u = prepare(&mut audio, ingress, &e).unwrap_err();
        assert_eq!(
            u.message, "The model `gpt-4o` does not accept audio.",
            "{ingress}"
        );
    }
    // Mistral counts no tokens, and Voxtral listens.
    let speaks = eff(&entry("mistral", "voxtral-small-2507"));
    let mut audio = Request::CountTokens(user(vec![Block::audio(Source::Url(
        "https://example.com/a.mp3".into(),
    ))]));
    let u = prepare(&mut audio, DialectId::OpenAiChat, &speaks).unwrap_err();
    assert_eq!(u.capability, "token counting");
    assert_eq!(u.param, Some("model"));
    assert_eq!(
        u.message,
        "The model `voxtral-small-2507` cannot count tokens, and Kaeso can't estimate audio or video."
    );
    let mut counted = Request::CountTokens(user(vec![Block::text("hi")]));
    let plan = prepare(
        &mut counted,
        DialectId::OpenAiResponses,
        &eff(&entry("openai", "gpt-4o")),
    )
    .unwrap();
    assert!(!plan.estimates_count, "OpenAI counts itself");
}

fn refusal(
    g: GenerateRequest,
    ingress: DialectId,
    e: &Effective,
) -> super::capability::Unsupported {
    let mut req = Request::Generate(g);
    prepare(&mut req, ingress, e).unwrap_err()
}

fn with_choice(choice: ToolChoice) -> GenerateRequest {
    let mut g =
        user(vec![Block::text("hi")]).with_tool(ToolDef::Function(FunctionTool::new("f", None)));
    g.tool_choice = Some(choice);
    g
}

#[test]
fn forced_tool_choice_is_refused_in_the_apps_words_where_the_model_rejects_it() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C, OpenAiResponses as R};
    for model in ["claude-fable-5-1", "claude-opus-5-5", "claude-sonnet-5-5"] {
        let e = eff(&entry("anthropic", model));
        assert_eq!(e.fields.forced_tool_choice, Some(false), "{model}");
        let cases = [
            (C, ToolChoice::Required, "`tool_choice` `required`"),
            (
                C,
                ToolChoice::Tool("f".into()),
                "a named function in `tool_choice`",
            ),
            (R, ToolChoice::Required, "`tool_choice` `required`"),
            (
                R,
                ToolChoice::Tool("f".into()),
                "a named function in `tool_choice`",
            ),
            (A, ToolChoice::Required, "`tool_choice` `any`"),
            (A, ToolChoice::Tool("f".into()), "`tool_choice` `tool`"),
        ];
        for (ingress, choice, words) in cases {
            let u = refusal(with_choice(choice.clone()), ingress, &e);
            assert_eq!(u.capability, "forced tool choice");
            assert_eq!(u.param, Some("tool_choice"));
            assert_eq!(
                u.message,
                format!(
                    "The model `{model}` does not accept {words}; send `auto` and name the tool in the prompt."
                )
            );
            let mut count = Request::CountTokens(with_choice(choice));
            assert!(
                prepare(&mut count, ingress, &e).is_err(),
                "{model} {ingress}"
            );
        }
        for choice in [ToolChoice::Auto, ToolChoice::None] {
            for ingress in [A, C, R] {
                assert!(check(with_choice(choice.clone()), ingress, &e).is_ok());
            }
        }
    }
    for model in [
        "claude-fable-5",
        "claude-opus-5",
        "claude-sonnet-4-6",
        "claude-haiku-5-5",
    ] {
        let e = eff(&entry("anthropic", model));
        assert_eq!(e.fields.forced_tool_choice, None, "{model}");
        assert!(
            check(with_choice(ToolChoice::Required), C, &e).is_ok(),
            "{model}"
        );
    }
    let mut e = entry("anthropic", "claude-opus-5-5");
    e.overrides.forced_tool_choice = Some(true);
    assert!(check(with_choice(ToolChoice::Required), C, &eff(&e)).is_ok());
}

#[test]
fn capability_refusals_name_the_apps_own_field() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C, OpenAiResponses as R};
    let opus55 = eff(&entry("anthropic", "claude-opus-5-5"));
    for (ingress, param) in [
        (C, "reasoning_effort"),
        (R, "reasoning.effort"),
        (A, "output_config.effort"),
    ] {
        let u = refusal(with_effort("turbo"), ingress, &opus55);
        assert_eq!(u.param, Some(param), "{ingress}");
        assert_eq!(
            u.message,
            "The model `claude-opus-5-5` supports the effort levels `low`, `medium`, `high`, `xhigh`, `max`; `turbo` is not one of them."
        );
    }
    let gpt35 = eff(&entry("openai", "gpt-3.5-turbo"));
    let mut schema = user(vec![Block::text("hi")]);
    schema.output = OutputSpec::JsonSchema(JsonSchemaSpec::new(RawJson::empty_object()));
    for (ingress, param) in [
        (C, "response_format"),
        (R, "text.format"),
        (A, "output_config.format"),
    ] {
        assert_eq!(refusal(schema.clone(), ingress, &gpt35).param, Some(param));
    }
    let image = user(vec![Block::image(
        Source::base64("image/png", "AAAA").unwrap(),
    )]);
    for (ingress, param) in [(C, "messages"), (R, "input"), (A, "messages")] {
        assert_eq!(refusal(image.clone(), ingress, &gpt35).param, Some(param));
    }
    let gpt4o = eff(&entry("openai", "gpt-4o"));
    assert_eq!(
        refusal(with_budget(2_048, ReasoningMode::Enabled), A, &gpt4o).param,
        Some("thinking")
    );
}

fn adaptive(effort: Option<&str>) -> GenerateRequest {
    let mut g = user(vec![Block::text("hi")]);
    let mut r = ReasoningConfig::default();
    r.mode = Some(ReasoningMode::Adaptive);
    r.effort = effort.map(ReasoningEffort::from_wire);
    g.reasoning = Some(r);
    g
}

#[test]
fn every_claude_model_without_adaptive_thinking_gets_a_budget_instead() {
    for model in [
        "claude-opus-4-5",
        "claude-opus-4-5-20251101",
        "claude-haiku-4-5",
        "claude-sonnet-4-5",
    ] {
        let e = eff(&entry("anthropic", model));
        let mut req = Request::Generate(adaptive(None));
        let plan = prepare(&mut req, DialectId::AnthropicMessages, &e).unwrap();
        assert_eq!(plan.adapted, ["thinking"], "{model}");
        let Request::Generate(g) = &req else { panic!() };
        assert_eq!(
            g.reasoning.as_ref().unwrap().mode,
            Some(ReasoningMode::Enabled),
            "{model}"
        );
    }
    let opus45 = eff(&entry("anthropic", "claude-opus-4-5"));
    assert!(check(with_effort("high"), DialectId::AnthropicMessages, &opus45).is_ok());
    assert!(check(with_effort("high"), DialectId::OpenAiChat, &opus45).is_ok());
    let haiku45 = eff(&entry("anthropic", "claude-haiku-4-5"));
    assert_eq!(
        effort_left_out("low", DialectId::AnthropicMessages, &haiku45),
        ["output_config.effort"]
    );
    assert!(check(with_effort("low"), DialectId::OpenAiResponses, &haiku45).is_ok());
    let sonnet46 = eff(&entry("anthropic", "claude-sonnet-4-6"));
    assert!(
        check(
            adaptive(Some("high")),
            DialectId::AnthropicMessages,
            &sonnet46
        )
        .is_ok()
    );
}

#[derive(Debug, PartialEq, Eq)]
enum Found {
    Alias(String),
    Model(*const Entry, Via),
}

fn found(r: Result<Resolved<'_>, ResolveError>) -> Result<Found, ResolveError> {
    r.map(|r| match r {
        Resolved::Alias(a) => Found::Alias(a.name.clone()),
        Resolved::Model(e, v) => Found::Model(std::ptr::from_ref(e), v),
    })
}

fn linear_resolve(name: &str, entries: &[Entry], aliases: &[Alias]) -> Result<Found, ResolveError> {
    if let Some(alias) = aliases.iter().find(|a| a.name == name) {
        return Ok(Found::Alias(alias.name.clone()));
    }
    match linear_model(name, entries) {
        Err(ResolveError::NotInCatalogue(_)) => {
            let alike: Vec<&Alias> = aliases
                .iter()
                .filter(|a| spelling(&a.name) == spelling(name))
                .collect();
            match alike.as_slice() {
                [] => Err(ResolveError::NotInCatalogue(name.to_owned())),
                [one] => Ok(Found::Alias(one.name.clone())),
                many => Err(ResolveError::SpelledLikeSeveral {
                    name: name.to_owned(),
                    aliases: many.iter().map(|a| a.name.clone()).collect(),
                }),
            }
        }
        found => found.map(|(e, v)| Found::Model(std::ptr::from_ref(e), v)),
    }
}

fn linear_model<'a>(name: &str, entries: &'a [Entry]) -> Result<(&'a Entry, Via), ResolveError> {
    if let Some((provider, model)) = name.split_once('/')
        && let Some(entry) = entries
            .iter()
            .find(|e| e.provider == provider && e.model_id == model)
    {
        return Ok((entry, Via::Prefixed));
    }
    let native: Vec<&Entry> = entries.iter().filter(|e| e.model_id == name).collect();
    match native.as_slice() {
        [] => Err(ResolveError::NotInCatalogue(name.to_owned())),
        [one] => Ok((one, Via::Native)),
        many => Err(ResolveError::Ambiguous {
            name: name.to_owned(),
            providers: many.iter().map(|e| e.provider.clone()).collect(),
        }),
    }
}

fn linear_shadows(name: &str, entries: &[Entry], snapshot: &kpmr::Catalogue) -> bool {
    entries
        .iter()
        .any(|e| e.model_id == name || format!("{}/{}", e.provider, e.model_id) == name)
        || snapshot
            .providers
            .values()
            .any(|p| p.models.contains_key(name))
}

mod indexed {
    use proptest::prelude::*;

    use super::*;

    const PROVIDERS: &[&str] = &["openai", "anthropic", "deepseek", "a-b"];
    const MODELS: &[&str] = &["m1", "m2", "gpt-4o", "x/y", "m1/z", ""];
    const NAMES: &[&str] = &[
        "fast",
        "m1",
        "gpt-4o",
        "openai/m1",
        "x/y",
        "Fast",
        "gpt_4o",
        "GPT 4o",
        " fast",
        "M1",
    ];

    fn id(n: u8) -> Uuid {
        Uuid::from_u128(u128::from(n))
    }

    fn entries() -> impl Strategy<Value = Vec<Entry>> {
        prop::collection::vec(
            (
                0u8..12,
                prop::sample::select(PROVIDERS),
                prop::sample::select(MODELS),
            )
                .prop_map(|(n, p, m)| Entry {
                    id: id(n),
                    ..entry(p, m)
                }),
            0..10,
        )
    }

    fn aliases() -> impl Strategy<Value = Vec<Alias>> {
        prop::collection::vec(
            (prop::sample::select(NAMES), 0u8..14).prop_map(|(name, n)| alias(name, id(n))),
            0..6,
        )
    }

    fn names() -> impl Strategy<Value = String> {
        prop_oneof![
            prop::sample::select(NAMES).prop_map(str::to_owned),
            prop::sample::select(MODELS).prop_map(str::to_owned),
            (
                prop::sample::select(PROVIDERS),
                prop::sample::select(MODELS)
            )
                .prop_map(|(p, m)| format!("{p}/{m}")),
            "[a-z/]{0,6}",
        ]
    }

    proptest! {
        #[test]
        fn the_index_resolves_every_name_as_the_linear_scan_did(
            entries in entries(),
            aliases in aliases(),
            name in names(),
        ) {
            let catalogue = Catalogue::new(entries, aliases);
            prop_assert_eq!(
                found(catalogue.resolve(&name)),
                linear_resolve(&name, catalogue.entries(), catalogue.aliases())
            );
            let empty = kpmr::Catalogue::default();
            prop_assert_eq!(
                catalogue.shadows(&name, &empty),
                linear_shadows(&name, catalogue.entries(), &empty)
            );
            prop_assert_eq!(
                catalogue.sharing(&name),
                catalogue.entries().iter().filter(|e| e.model_id == name).count()
            );
            for e in catalogue.entries() {
                prop_assert_eq!(
                    catalogue.entry(e.id).map(std::ptr::from_ref),
                    catalogue.entries().iter().find(|x| x.id == e.id).map(std::ptr::from_ref)
                );
                let of: Vec<&Alias> = catalogue.aliases_of(e.id).collect();
                let scanned: Vec<&Alias> =
                    catalogue.aliases().iter().filter(|a| a.route.uses(CatalogueModelId::from_uuid(e.id))).collect();
                prop_assert_eq!(of, scanned);
            }
        }
    }

    #[test]
    #[ignore = "timing; run with --ignored --nocapture"]
    fn resolving_against_a_large_catalogue_is_timed() {
        let entries: Vec<Entry> = (0..20_000)
            .map(|i| entry(&format!("p{}", i % 200), &format!("model-{}", i / 2)))
            .collect();
        let aliases: Vec<Alias> = (0..2_000)
            .map(|i| alias(format!("alias-{i}"), entries[i * 10].id))
            .collect();
        let names: Vec<String> = (0..1_000)
            .flat_map(|i| {
                [
                    format!("alias-{}", i * 2),
                    format!("p{}/model-{}", (i * 20) % 200, i * 10),
                    format!("model-{}", i * 10),
                    format!("missing-{i}"),
                ]
            })
            .collect();
        let started = std::time::Instant::now();
        let catalogue = Catalogue::new(entries, aliases);
        let built = started.elapsed();
        let time = |f: &dyn Fn(&str) -> bool| {
            let started = std::time::Instant::now();
            let found = names.iter().filter(|n| f(n)).count();
            (
                started.elapsed() / u32::try_from(names.len()).unwrap(),
                found,
            )
        };
        let (linear, linear_found) =
            time(&|n| linear_resolve(n, catalogue.entries(), catalogue.aliases()).is_ok());
        let (indexed, indexed_found) = time(&|n| catalogue.resolve(n).is_ok());
        assert_eq!(linear_found, indexed_found);
        println!(
            "20000 entries, 2000 aliases, {} names: index built in {built:?}; per name: linear {linear:?}, indexed {indexed:?}",
            names.len()
        );
    }
}

fn custom_provider(id: &str, generation: DialectId) -> crate::providers::CustomProvider {
    crate::providers::CustomProvider::new(crate::providers::Draft {
        uuid: Uuid::now_v7(),
        id: provider::ProviderId::parse(id).unwrap(),
        name: "Internal proxy".into(),
        base_url: "https://proxy.example.com".into(),
        auth: crate::providers::CustomAuth::XApiKey,
        generation,
        embeddings: None,
        count_tokens: None,
        more_formats: Vec::new(),
        server: None,
        media: Vec::new(),
        decisions: None,
    })
    .unwrap()
}

#[test]
fn a_custom_providers_model_resolves_only_in_its_organization_with_the_values_set_by_hand() {
    let mut e = entry("anthropic", "claude-haiku-4-5");
    e.custom = true;
    e.overrides = Fields {
        input_price: Some(dec!(0.5)),
        output_price: Some(dec!(1)),
        context_limit: Some(8192),
        ..Fields::default()
    };
    let org = OrgProviders::new(vec![custom_provider(
        "anthropic",
        DialectId::AnthropicMessages,
    )]);
    let own = effective(&e, &snapshot(), &org).unwrap();
    assert_eq!(own.provider.name(), "Internal proxy");
    assert_eq!(own.dialect, DialectId::AnthropicMessages);
    assert_eq!(own.fields.context_limit, Some(8192));
    assert_eq!(
        own.fields.adaptive_thinking, None,
        "no KPMR value reaches a custom provider's model"
    );
    assert_eq!(own.fields.output_limit, None);

    let mut vllm = entry("my-vllm", "llama-3.3-70b");
    vllm.custom = true;
    let org = OrgProviders::new(vec![custom_provider("my-vllm", DialectId::OpenAiChat)]);
    assert_eq!(
        effective(&vllm, &snapshot(), &org).unwrap().dialect,
        DialectId::OpenAiChat
    );
    assert!(
        effective(&vllm, &snapshot(), &OrgProviders::default()).is_none(),
        "another organization cannot resolve the provider"
    );
}

#[test]
fn a_custom_provider_counts_tokens_only_when_it_names_its_generation_dialect() {
    let org = OrgProviders::new(vec![custom_provider(
        "my-proxy",
        DialectId::AnthropicMessages,
    )]);
    let mut e = entry("my-proxy", "claude-x");
    e.custom = true;
    let e = effective(&e, &snapshot(), &org).unwrap();
    let mut count = Request::CountTokens(user(vec![Block::text("hi")]));
    let plan = prepare(&mut count, DialectId::AnthropicMessages, &e).unwrap();
    assert!(plan.estimates_count, "Kaeso estimates instead");
    assert_eq!(estimate_of(&count), Some(5));
    assert!(
        Fields {
            egress_dialect: Some(DialectId::OpenAiChat),
            ..Fields::default()
        }
        .validate(&e.provider)
        .is_err(),
        "a custom provider speaks only the dialects it names"
    );
}

#[test]
fn alibaba_models_speak_chat_completions_and_take_effort_levels_only_where_listed() {
    let flash = eff(&entry("alibaba", "qwen3.7-flash"));
    assert_eq!(flash.dialect, DialectId::OpenAiChat);
    assert_eq!(flash.provider.chat().provider, "QwenCloud");
    assert!(!flash.is_embeddings());
    assert_eq!(
        (flash.fields.input_price, flash.fields.output_price),
        (Some(dec!(0.03)), Some(dec!(0.13)))
    );
    assert!(effort_levels(&flash, DialectId::OpenAiResponses).is_empty());
    kept("none", DialectId::OpenAiChat, &flash);
    assert_eq!(
        effort_left_out("low", DialectId::OpenAiResponses, &flash),
        ["reasoning.effort"]
    );
    let effort = eff(&entry("alibaba", "qwen3.8-flash"));
    assert_eq!(
        effort_levels(&effort, DialectId::OpenAiChat),
        ["low", "medium", "xhigh"]
    );
    kept("low", DialectId::OpenAiResponses, &effort);
}

#[test]
fn cerebras_models_speak_chat_completions_with_kpmrs_prices_limits_and_effort_levels() {
    let gpt_oss = eff(&entry("cerebras", "gpt-oss-120b"));
    assert_eq!(gpt_oss.dialect, DialectId::OpenAiChat);
    assert_eq!(gpt_oss.provider.chat().provider, "Cerebras");
    assert_eq!(
        (gpt_oss.fields.input_price, gpt_oss.fields.output_price),
        (Some(dec!(0.35)), Some(dec!(0.75)))
    );
    assert_eq!(
        (gpt_oss.fields.context_limit, gpt_oss.fields.output_limit),
        (Some(131_072), Some(40_960))
    );
    assert_eq!(
        effort_levels(&gpt_oss, DialectId::AnthropicMessages),
        ["low", "medium", "high"]
    );
    kept("high", DialectId::OpenAiResponses, &gpt_oss);
    assert_eq!(
        nearest("minimal", DialectId::OpenAiChat, &gpt_oss).0,
        Some(ReasoningEffort::Low)
    );
    let qwen = eff(&entry("cerebras", "qwen-3.8-27b"));
    assert_eq!(
        effort_levels(&qwen, DialectId::OpenAiChat),
        ["none", "low", "medium", "high"]
    );
    kept("none", DialectId::OpenAiResponses, &qwen);
}

fn adapted(
    g: GenerateRequest,
    ingress: DialectId,
    e: &Effective,
) -> (Option<ReasoningEffort>, Option<ReasoningMode>, Vec<String>) {
    let mut req = Request::Generate(g);
    let plan = prepare(&mut req, ingress, e).unwrap();
    let Request::Generate(g) = req else {
        unreachable!()
    };
    let r = g.reasoning.unwrap_or_default();
    (r.effort, r.mode, plan.adapted)
}

fn thinking_off() -> GenerateRequest {
    let mut g = user(vec![Block::text("hi")]);
    let mut r = ReasoningConfig::default();
    r.mode = Some(ReasoningMode::Disabled);
    g.reasoning = Some(r);
    g
}

#[test]
fn thinking_off_becomes_the_lowest_effort_of_a_model_that_always_reasons() {
    use DialectId::{AnthropicMessages as A, OpenAiChat as C, OpenAiResponses as R};
    let gpt_oss = eff(&entry("cerebras", "gpt-oss-120b"));
    assert_eq!(
        adapted(thinking_off(), A, &gpt_oss),
        (
            Some(ReasoningEffort::Low),
            None,
            vec!["thinking".to_owned()]
        )
    );
    assert_eq!(
        adapted(with_effort("none"), C, &gpt_oss),
        (
            Some(ReasoningEffort::Low),
            None,
            vec!["reasoning_effort".to_owned()]
        )
    );
    assert_eq!(
        adapted(with_effort("none"), R, &gpt_oss),
        (
            Some(ReasoningEffort::Low),
            None,
            vec!["reasoning.effort".to_owned()]
        )
    );
    let gpt5 = eff(&entry("openai", "gpt-5"));
    assert_eq!(
        adapted(with_effort("none"), C, &gpt5).0,
        Some(ReasoningEffort::Minimal),
        "the lowest level, not the first one listed"
    );

    let qwen = eff(&entry("cerebras", "qwen-3.8-27b"));
    assert_eq!(
        adapted(thinking_off(), A, &qwen).2,
        Vec::<String>::new(),
        "a model that lists `none` takes it"
    );
    kept("none", C, &qwen);
    for model in ["deepseek-flash", "deepseek-v4-pro"] {
        let deepseek = eff(&entry("deepseek", model));
        assert_eq!(
            adapted(thinking_off(), A, &deepseek).2,
            Vec::<String>::new(),
            "{model} turns thinking off with `none`"
        );
        kept("none", C, &deepseek);
    }
    let haiku = eff(&entry("anthropic", "claude-haiku-4-5"));
    assert_eq!(
        adapted(thinking_off(), C, &haiku),
        (None, Some(ReasoningMode::Disabled), Vec::new()),
        "Claude turns thinking off itself"
    );
    let gpt4o = eff(&entry("openai", "gpt-4o"));
    assert_eq!(
        adapted(thinking_off(), A, &gpt4o).2,
        Vec::<String>::new(),
        "a model that doesn't reason is left alone"
    );
    kept("high", C, &gpt_oss);
}

#[test]
fn zai_models_speak_anthropic_messages_with_kpmrs_prices_and_limits() {
    let glm = eff(&entry("zai", "glm-5.3"));
    assert_eq!(glm.dialect, DialectId::AnthropicMessages);
    assert_eq!(glm.provider.name(), "Z.ai");
    assert_eq!(
        (
            glm.fields.input_price,
            glm.fields.output_price,
            glm.fields.cache_read_price
        ),
        (Some(dec!(1.4)), Some(dec!(4.4)), Some(dec!(0.26)))
    );
    assert_eq!(
        (glm.fields.context_limit, glm.fields.output_limit),
        (Some(1_000_000), Some(131_072))
    );
    let flash = eff(&entry("zai", "glm-5.3-flash"));
    assert!(
        flash
            .fields
            .input_modalities
            .as_ref()
            .is_some_and(|m| m.iter().any(|m| m == "image"))
    );
}

#[test]
fn minimax_models_speak_anthropic_messages_with_kpmrs_prices_and_limits() {
    let m3 = eff(&entry("minimax", "MiniMax-M3"));
    assert_eq!(m3.dialect, DialectId::AnthropicMessages);
    assert_eq!(m3.provider.messages().provider, "MiniMax");
    assert_eq!(
        (
            m3.fields.input_price,
            m3.fields.output_price,
            m3.fields.cache_read_price
        ),
        (Some(dec!(0.3)), Some(dec!(1.2)), Some(dec!(0.06)))
    );
    assert_eq!(
        (m3.fields.context_limit, m3.fields.output_limit),
        (Some(1_000_000), Some(524_288))
    );
    let flash = eff(&entry("minimax", "MiniMax-M3.1-Flash"));
    assert_eq!(
        (flash.fields.input_price, flash.fields.output_price),
        (Some(dec!(0.15)), Some(dec!(0.6)))
    );
}

#[test]
fn google_models_speak_gemini_with_kpmrs_prices_and_their_embeddings_embed() {
    use DialectId::{AnthropicMessages as A, OpenAiResponses as R};
    let flash = eff(&entry("google", "gemini-3.5-flash-lite"));
    assert_eq!(flash.dialect, DialectId::Gemini);
    assert_eq!(
        flash.provider.gemini(),
        kaeso_codecs::gemini::GeminiProfile::GOOGLE_AI_STUDIO
    );
    assert!(!flash.is_embeddings());
    assert_eq!(
        (
            flash.fields.input_price,
            flash.fields.output_price,
            flash.fields.cache_read_price
        ),
        (Some(dec!(0.3)), Some(dec!(2.5)), Some(dec!(0.03)))
    );
    assert_eq!(
        (flash.fields.context_limit, flash.fields.output_limit),
        (Some(1_048_576), Some(65_536))
    );
    let pro = eff(&entry("google", "gemini-3.1-pro-preview"));
    assert_eq!(
        (pro.fields.input_price, pro.fields.output_price),
        (Some(dec!(2)), Some(dec!(12)))
    );
    for model in ["gemini-embedding-2", "gemini-embedding-001"] {
        let embed = eff(&entry("google", model));
        assert_eq!(embed.dialect, DialectId::GeminiEmbeddings, "{model}");
        assert!(embed.is_embeddings(), "{model}");
    }
    assert_eq!(
        eff(&entry("google", "gemini-embedding-2"))
            .fields
            .input_price,
        Some(dec!(0.2))
    );

    assert_eq!(
        effort_levels(&flash, A),
        ["minimal", "low", "medium", "high"]
    );
    kept("low", R, &flash);
    assert_eq!(
        nearest("minimal", R, &pro),
        (
            Some(ReasoningEffort::Low),
            vec!["reasoning.effort".to_owned()]
        )
    );
    assert_eq!(nearest("xhigh", A, &flash).0, Some(ReasoningEffort::High));
    let budgeted = eff(&entry("google", "gemini-2.5-flash-lite"));
    assert_eq!(effort_left_out("high", R, &budgeted), ["reasoning.effort"]);
    for model in [&budgeted, &flash] {
        let sent = check(with_budget(2_048, ReasoningMode::Enabled), A, model).unwrap();
        let Request::Generate(g) = sent else {
            unreachable!()
        };
        let r = g.reasoning.unwrap();
        assert_eq!((r.budget_tokens, r.effort), (Some(2_048), None));
    }
}

#[test]
fn agent_platform_models_speak_gemini_and_its_embeddings_models_are_refused() {
    let flash = eff(&entry("gemini-agent-platform", "gemini-3.5-flash"));
    assert_eq!(flash.dialect, DialectId::Gemini);
    assert!(!flash.is_embeddings());
    assert!(flash.fields.input_price.is_some());
    let embed = eff(&entry("gemini-agent-platform", "gemini-embedding-001"));
    assert!(embed.is_embeddings());
    let mut req = Request::Embed(EmbedRequest::new(
        "gemini-embedding-001",
        vec![EmbedInput::Text("x".into())],
    ));
    let refused = prepare(&mut req, DialectId::OpenAiEmbeddings, &embed).unwrap_err();
    assert_eq!(
        refused.message,
        "Kaeso calls no embeddings models on Gemini Enterprise Agent Platform, so `gemini-embedding-001` can't create embeddings."
    );
    let mut generate = Request::Generate(GenerateRequest::new("gemini-embedding-001"));
    assert!(
        prepare(&mut generate, DialectId::OpenAiChat, &embed)
            .unwrap_err()
            .message
            .contains("embeddings model")
    );
}

#[test]
fn agent_platform_models_go_in_the_format_of_their_family_and_count_where_it_counts() {
    let claude = eff(&entry("gemini-agent-platform", "claude-opus-4-5@20251101"));
    assert_eq!(claude.dialect, DialectId::AnthropicMessages);
    let llama = eff(&entry(
        "gemini-agent-platform",
        "meta/llama-4-maverick-17b-128e-instruct-maas",
    ));
    assert_eq!(llama.dialect, DialectId::OpenAiChat);
    assert_eq!(
        eff(&entry("gemini-agent-platform", "gemini-3.5-flash")).dialect,
        DialectId::Gemini
    );
    let p = &claude.provider;
    assert_eq!(
        p.count_tokens_for(DialectId::AnthropicMessages),
        Some(DialectId::AnthropicMessages)
    );
    assert_eq!(p.count_tokens_for(DialectId::OpenAiChat), None);
    assert_eq!(
        p.count_tokens_for(DialectId::Gemini),
        Some(DialectId::Gemini)
    );
    let mut count = Request::CountTokens(GenerateRequest::new("meta/llama"));
    let plan = prepare(&mut count, DialectId::AnthropicMessages, &llama).unwrap();
    assert!(plan.estimates_count);
    assert_eq!(
        estimate_of(&count),
        Some(0),
        "Kaeso estimates, here an empty request"
    );
    let mut count = Request::CountTokens(GenerateRequest::new("claude-opus-4-5@20251101"));
    let plan = prepare(&mut count, DialectId::AnthropicMessages, &claude).unwrap();
    assert_eq!(
        (plan.dialect, plan.estimates_count),
        (DialectId::AnthropicMessages, false)
    );
    let mut sent_as = entry("gemini-agent-platform", "claude-opus-4-5@20251101");
    sent_as.overrides.egress_dialect = Some(DialectId::OpenAiChat);
    assert_eq!(eff(&sent_as).dialect, DialectId::OpenAiChat);
    let openai = eff(&entry("openai", "gpt-4o"));
    assert_eq!(
        openai.provider.count_tokens_for(DialectId::OpenAiChat),
        Some(DialectId::OpenAiResponses),
        "a provider without routes counts in its one format"
    );
}

// As KPMR states Grok 5 Beta from https://docs.grok.com/developers/grok-5-beta: always reasoning, without
// `xhigh`, over the Responses API only and with other prices for long prompts.
fn grok_5() -> Effective {
    let json = catalogue(
        r#"{"xai":{"id":"xai","models":{"grok-5-beta":{"id":"grok-5-beta","kind":"generation","status":"preview","family":"grok","modalities":{"input":["text","image"],"output":["text"]},"limits":{"context":576000,"output":128000},"pricing":{"unit":"usd_per_million_tokens","input":"1","output":"3","cache_read":"0.1","tiers":[{"context_above":256000,"input":"2","output":"6","cache_read":"0.2"}]},"capabilities":{"tool_call":true,"structured_output":true,"temperature":true,"attachments":true,"reasoning":true},"reasoning":{"efforts":["low","medium","high","max"]},"gateway":{"egress_dialect":"openai_responses","router":false}}}}}"#,
    );
    let snap = kpmr::parse(&json, &crate::provider::known_ids())
        .unwrap()
        .catalogue;
    let e = entry("xai", "grok-5-beta");
    effective(&e, &snap, &OrgProviders::default()).unwrap()
}

#[test]
fn grok_5_gets_only_the_efforts_it_takes_and_its_own_price_step() {
    let eff = grok_5();
    assert_eq!(eff.dialect, DialectId::OpenAiResponses);
    for (asked, sent) in [
        ("none", "low"),
        ("medium", "medium"),
        ("xhigh", "high"),
        ("max", "max"),
    ] {
        let mut g = GenerateRequest::new("grok-5-beta");
        g.messages = vec![Message::user("Hi")];
        let mut reasoning = ReasoningConfig::default();
        reasoning.effort = Some(ReasoningEffort::from_wire(asked));
        g.reasoning = Some(reasoning);
        let mut req = Request::Generate(g);
        prepare(&mut req, DialectId::OpenAiChat, &eff).unwrap();
        let Request::Generate(g) = req else {
            unreachable!()
        };
        let effort = g.reasoning.unwrap().effort.unwrap();
        assert_eq!(effort.as_wire(), sent, "{asked}");
    }
    let output = |prompt| crate::cost::prices_for_prompt(&eff.fields, prompt).output_price;
    assert_eq!(output(255_999), Some(dec!(3)));
    assert_eq!(output(256_001), Some(dec!(6)));
}

#[test]
fn a_short_output_limit_counts_reasoning_only_where_the_model_does() {
    let cap = |eff: &Effective| {
        let mut g = GenerateRequest::new("m");
        g.sampling.max_output_tokens = Some(5);
        let mut g = Sent::Owned(g);
        let fit = fit_responses(&mut g, DialectId::OpenAiChat, eff, None);
        assert_eq!(g.sampling.max_output_tokens, Some(16));
        fit.cap.unwrap().cache_key()
    };
    let five = crate::estimate::OutputCap::new(5);
    assert_eq!(cap(&grok_5()), five.cache_key());
    assert_eq!(
        cap(&eff(&entry("xai", "grok-4.7"))),
        five.of_visible_output().cache_key()
    );
}

fn image_feed() -> kpmr::Catalogue {
    let json = catalogue(
        r#"{"xai":{"id":"xai","models":{"grok-imagine-image-2.0":{"id":"grok-imagine-image-2.0","kind":"image","modalities":{"input":["text","image"],"output":["image"]},"pricing":{"unit":"usd_per_million_tokens","input_image":"8","output_image":"30","cache_read_image":"2","per_unit":[{"per":"image","of":"output","usd":"0.04","size":null,"quality":"low","resolution":"1K","audio":null,"estimate":false},{"per":"image","of":"input","usd":"0.01","estimate":true},{"per":"furlong","of":"output","usd":"1"},{"per":"image","of":"output"}]}}}}}"#,
    );
    kpmr::parse(&json, &crate::provider::known_ids())
        .unwrap()
        .catalogue
}

#[test]
fn kpmrs_media_prices_reach_the_catalogue_until_a_price_is_negotiated() {
    let snap = image_feed();
    let fields = |overrides: Fields| {
        let mut e = entry("xai", "grok-imagine-image-2.0");
        e.overrides = overrides;
        effective(&e, &snap, &OrgProviders::default())
            .unwrap()
            .fields
    };
    let listed = fields(Fields::default());
    assert_eq!(listed.input_image_price, Some(dec!(8)));
    assert_eq!(listed.output_image_price, Some(dec!(30)));
    assert_eq!(listed.cache_read_image_price, Some(dec!(2)));
    let units = listed.unit_prices.unwrap();
    assert_eq!(
        units.len(),
        3,
        "a unit price without `usd` is skipped, the rest kept"
    );
    assert_eq!(units[0].resolution.as_deref(), Some("1K"));
    assert!(units[1].estimate);
    let negotiated = fields(Fields {
        output_price: Some(dec!(1)),
        ..Fields::default()
    });
    assert_eq!(negotiated.output_image_price, None);
    assert_eq!(negotiated.unit_prices, None);
    let both = fields(Fields {
        output_price: Some(dec!(1)),
        output_image_price: Some(dec!(20)),
        unit_prices: Some(vec![]),
        ..Fields::default()
    });
    assert_eq!(both.output_image_price, Some(dec!(20)));
    assert_eq!(
        both.input_image_price,
        Some(dec!(8)),
        "one image price by hand keeps the others"
    );
    assert_eq!(both.unit_prices, Some(vec![]));
}

#[test]
fn media_prices_set_by_hand_are_checked() {
    let openai = ProviderRef::from(provider::provider("openai").unwrap());
    let unit = |per: &str, of: &str, usd: Decimal| UnitPrice {
        per: per.into(),
        of: of.into(),
        usd,
        ..UnitPrice::default()
    };
    let ok = Fields {
        input_image_price: Some(dec!(8)),
        unit_prices: Some(vec![
            unit("image", "output", dec!(0.04)),
            unit("megapixel", "output", dec!(0.08)),
            unit("query", "input", dec!(0.002)),
        ]),
        ..Fields::default()
    };
    ok.validate(&openai).unwrap();
    for of in ["output", "session"] {
        assert!(!UnitPrice::applies("query", of), "{of}");
    }
    assert!(UnitPrice::applies("query", "input"));
    for (fields, param) in [
        (
            Fields {
                output_image_price: Some(dec!(1000001)),
                ..Fields::default()
            },
            "output_image_price",
        ),
        (
            Fields {
                unit_prices: Some(vec![unit("frame", "output", dec!(1))]),
                ..Fields::default()
            },
            "unit_prices",
        ),
        (
            Fields {
                unit_prices: Some(vec![unit("image", "both", dec!(1))]),
                ..Fields::default()
            },
            "unit_prices",
        ),
        (
            Fields {
                unit_prices: Some(vec![unit("query", "output", dec!(0.002))]),
                ..Fields::default()
            },
            "unit_prices",
        ),
        (
            Fields {
                unit_prices: Some(vec![unit("image", "output", dec!(0.0000000001))]),
                ..Fields::default()
            },
            "unit_prices",
        ),
        (
            Fields {
                unit_prices: Some(vec![unit("image", "output", dec!(1)); 33]),
                ..Fields::default()
            },
            "unit_prices",
        ),
    ] {
        assert_eq!(fields.validate(&openai).unwrap_err().field, param);
    }
    let mut patched = Fields::default();
    patched
        .patch(
            &serde_json::from_str(
                r#"{"unit_prices":[{"per":"image","of":"output","usd":"0.02","quality":"high"}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        patched.unit_prices.unwrap()[0].quality.as_deref(),
        Some("high")
    );
    let wrong = Fields::default().clone().patch(
        &serde_json::from_str(r#"{"unit_prices":[{"per":"image","of":"output"}]}"#).unwrap(),
    );
    assert!(wrong.is_err());
}

#[test]
fn prices_by_mode_style_voices_video_pixels_length_and_session_can_be_set_by_hand() {
    let vercel = ProviderRef::from(provider::provider("vercel").unwrap());
    let mut patched = Fields::default();
    patched
        .patch(
            &serde_json::from_str(
                r#"{"unit_prices":[
                    {"per":"second","of":"output","usd":"0.392","mode":"pro","audio":true,"voice_control":true},
                    {"per":"image","of":"output","usd":"0.08","style":"vector_illustration"},
                    {"per":"image","of":"output","usd":"0.045","max_pixels":2610000},
                    {"per":"second","of":"output","usd":"0.105","duration_above":15},
                    {"per":"million_video_tokens","of":"output","usd":"4.3","input_video":true},
                    {"per":"second","of":"session","usd":"0.0008334"}
                ]}"#,
            )
            .unwrap(),
        )
        .unwrap();
    patched.validate(&vercel).unwrap();
    let units = patched.unit_prices.clone().unwrap();
    assert_eq!(units[0].voice_control, Some(true));
    assert_eq!(units[2].max_pixels, Some(2_610_000));
    assert_eq!(units[3].duration_above, Some(15));
    assert_eq!(units[4].input_video, Some(true));
    let session_image = Fields {
        unit_prices: Some(vec![UnitPrice {
            per: "image".into(),
            of: "session".into(),
            usd: dec!(1),
            ..UnitPrice::default()
        }]),
        ..Fields::default()
    };
    assert_eq!(
        session_image.validate(&vercel).unwrap_err().field,
        "unit_prices",
        "only time is counted for a session"
    );
    let stripped = units[0].without_conditions();
    assert_eq!(
        (
            stripped.mode,
            stripped.audio,
            stripped.voice_control,
            stripped.usd
        ),
        (None, None, None, dec!(0.392))
    );
}

#[test]
fn kpmrs_strict_prices_join_its_other_prices_per_unit() {
    let json = catalogue(
        r#"{"vercel":{"id":"vercel","models":{"recraft/recraft-v3":{"id":"recraft/recraft-v3","kind":"image","modalities":{"input":["text"],"output":["image"]},"pricing":{"unit":"usd_per_million_tokens","per_unit":[{"per":"image","of":"input","usd":"0.01"}],"per_unit_strict":[{"per":"image","of":"output","usd":"0.04","style":null},{"per":"image","of":"output","usd":"0.08","style":"vector_illustration"}]}},"recraft/recraft-v2":{"id":"recraft/recraft-v2","kind":"image","modalities":{"input":["text"],"output":["image"]},"pricing":{"unit":"usd_per_million_tokens","per_unit":[],"per_unit_strict":[{"per":"image","of":"output","usd":"0.022"},{"per":"image","of":"output","usd":"0.044","style":"vector_illustration","colour":"blue"}]}}}}}"#,
    );
    let snap = kpmr::parse(&json, &crate::provider::known_ids())
        .unwrap()
        .catalogue;
    let fields = |id: &str| {
        effective(&entry("vercel", id), &snap, &OrgProviders::default())
            .unwrap()
            .fields
    };
    let v3 = fields("recraft/recraft-v3").unit_prices.unwrap();
    assert_eq!(
        v3.iter()
            .map(|u| (u.of.as_str(), u.usd, u.style.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("input", dec!(0.01), None),
            ("output", dec!(0.04), None),
            ("output", dec!(0.08), Some("vector_illustration")),
        ]
    );
    assert_eq!(
        fields("recraft/recraft-v2").unit_prices,
        None,
        "a strict price with a condition Kaeso doesn't know leaves the model unpriced, not cheaper"
    );
}

#[test]
fn image_requests_go_to_the_providers_image_api_and_need_an_image_model() {
    use kaeso_kpp::{ImageInput, ImageOperation, ImageRequest, Source};
    let draw =
        || Request::Image(ImageRequest::new("m", ImageOperation::Generate).with_prompt("A fox"));
    let mut req = draw();
    let image = eff(&entry("openai", "gpt-image-2"));
    assert_eq!(
        prepare(&mut req, DialectId::OpenAiImages, &image)
            .unwrap()
            .dialect,
        DialectId::OpenAiImages
    );
    let gemini = eff(&entry("google", "gemini-3.1-flash-image"));
    assert_eq!(
        prepare(&mut draw(), DialectId::OpenAiImages, &gemini)
            .unwrap()
            .dialect,
        DialectId::Gemini
    );
    let flash = eff(&entry("google", "gemini-3.5-flash"));
    let refused = prepare(&mut draw(), DialectId::OpenAiImages, &flash).unwrap_err();
    assert_eq!(
        refused.message,
        "The model `gemini-3.5-flash` does not produce images."
    );
    let claude = eff(&entry("anthropic", "claude-haiku-4-5"));
    let refused = prepare(&mut draw(), DialectId::OpenAiImages, &claude).unwrap_err();
    assert_eq!(
        (refused.capability, refused.param),
        ("images", Some("model"))
    );
    let mut text_only = eff(&entry("openai", "gpt-image-2"));
    text_only.fields.input_modalities = Some(vec!["text".into()]);
    let mut edit = Request::Image(
        ImageRequest::new("m", ImageOperation::Edit)
            .with_prompt("hat")
            .with_image(ImageInput::new(
                Source::base64("image/png", "AA==").unwrap(),
            )),
    );
    assert_eq!(
        prepare(&mut edit, DialectId::OpenAiImages, &text_only)
            .unwrap_err()
            .param,
        Some("image")
    );
}

#[test]
fn a_custom_image_model_needs_its_modalities_and_a_price() {
    let image = |input: Option<Vec<String>>, unit: bool| Fields {
        input_modalities: input,
        output_modalities: Some(vec!["image".into()]),
        unit_prices: unit.then(|| {
            vec![UnitPrice {
                per: "image".into(),
                of: "output".into(),
                usd: dec!(0.02),
                ..UnitPrice::default()
            }]
        }),
        ..Fields::default()
    };
    image(Some(vec!["text".into()]), true)
        .validate_custom()
        .unwrap();
    let e = image(Some(vec!["text".into()]), false)
        .validate_custom()
        .unwrap_err();
    assert_eq!(
        (e.field.as_str(), e.message.as_str()),
        ("unit_prices", "A custom model needs unit_prices.")
    );
    let e = image(None, false).validate_custom().unwrap_err();
    assert_eq!(
        e.message,
        "A custom model needs input_modalities, unit_prices."
    );
    let priced = Fields {
        output_image_price: Some(dec!(30)),
        ..image(Some(vec!["text".into()]), false)
    };
    priced.validate_custom().unwrap();
    let text = Fields {
        output_modalities: Some(vec!["text".into(), "image".into()]),
        ..image(Some(vec!["text".into()]), true)
    };
    assert_eq!(text.validate_custom().unwrap_err().field, "context_limit");
}

#[test]
fn custom_speech_and_transcription_models_need_their_modalities_and_a_price() {
    let model = |input: &str, output: &str, unit: Option<&str>| Fields {
        input_modalities: Some(vec![input.into()]),
        output_modalities: Some(vec![output.into()]),
        unit_prices: unit.map(|per| {
            vec![UnitPrice {
                per: per.into(),
                of: "input".into(),
                usd: dec!(0.006),
                ..UnitPrice::default()
            }]
        }),
        ..Fields::default()
    };
    model("text", "audio", Some("million_characters"))
        .validate_custom()
        .unwrap();
    model("audio", "text", Some("minute"))
        .validate_custom()
        .unwrap();
    assert_eq!(
        model("audio", "text", None)
            .validate_custom()
            .unwrap_err()
            .field,
        "unit_prices"
    );
    let chat_with_audio = Fields {
        input_modalities: Some(vec!["text".into(), "audio".into()]),
        ..model("audio", "text", Some("minute"))
    };
    assert_eq!(
        chat_with_audio.validate_custom().unwrap_err().field,
        "context_limit"
    );
}

#[test]
fn fireworks_models_speak_chat_completions_with_kpmrs_prices_and_its_embeddings_embed() {
    let flash = eff(&entry(
        "fireworks-ai",
        "accounts/fireworks/models/glm-5p3-flash",
    ));
    assert_eq!(flash.dialect, DialectId::OpenAiChat);
    assert_eq!(flash.provider.chat().provider, "Fireworks AI");
    assert_eq!(
        (
            flash.fields.input_price,
            flash.fields.output_price,
            flash.fields.cache_read_price
        ),
        (Some(dec!(0.15)), Some(dec!(0.5)), Some(dec!(0.03)))
    );
    assert_eq!(
        effort_levels(&flash, DialectId::OpenAiChat),
        ["low", "high", "max"]
    );
    let embed = eff(&entry(
        "fireworks-ai",
        "accounts/fireworks/models/qwen3-embedding-8b",
    ));
    assert_eq!(embed.dialect, DialectId::OpenAiEmbeddings);
    assert_eq!(embed.fields.input_price, Some(dec!(0.1)));
    let nomic = eff(&entry("fireworks-ai", "nomic-ai/nomic-embed-text-v1.5"));
    assert_eq!(
        (nomic.dialect, nomic.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.008)))
    );
    let mut sent_as = entry("fireworks-ai", "accounts/fireworks/models/kimi-k3");
    sent_as.overrides.egress_dialect = Some(DialectId::AnthropicMessages);
    assert_eq!(eff(&sent_as).dialect, DialectId::AnthropicMessages);
}

#[test]
fn nebius_models_speak_chat_completions_with_kpmrs_prices_and_its_embeddings_embed() {
    let glm = eff(&entry("nebius", "zai-org/GLM-5.3"));
    assert_eq!(glm.dialect, DialectId::OpenAiChat);
    assert_eq!(glm.provider.chat().provider, "Nebius Token Factory");
    assert_eq!(
        (
            glm.fields.input_price,
            glm.fields.output_price,
            glm.fields.cache_read_price
        ),
        (Some(dec!(1.4)), Some(dec!(4.4)), Some(dec!(0.26)))
    );
    assert_eq!(
        effort_levels(
            &eff(&entry("nebius", "moonshotai/Kimi-K3")),
            DialectId::OpenAiChat
        ),
        ["none", "low", "medium", "high", "max"]
    );
    let embed = eff(&entry("nebius", "Qwen/Qwen3-Embedding-8B"));
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.01)))
    );
}

#[test]
fn ionos_models_speak_chat_completions_with_their_own_efforts_and_its_embedding_models_embed() {
    let qwen = eff(&entry("ionos", "Qwen/Qwen3.8-27B"));
    assert_eq!(qwen.dialect, DialectId::OpenAiChat);
    assert_eq!(qwen.provider.chat().provider, "IONOS AI Model Hub");
    assert_eq!(
        (qwen.fields.input_price, qwen.fields.output_price),
        (Some(dec!(0.45)), Some(dec!(2.7)))
    );
    assert_eq!(
        effort_levels(&qwen, DialectId::OpenAiChat),
        ["none", "low", "medium", "xhigh"]
    );
    let oss = eff(&entry("ionos", "openai/gpt-oss-120b"));
    assert_eq!(
        effort_levels(&oss, DialectId::OpenAiChat),
        ["low", "medium", "high"]
    );
    let embed = eff(&entry("ionos", "BAAI/bge-m3"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.02)))
    );
    let models = &snapshot().providers["ionos"].models;
    assert_eq!(models.len(), 13);
    assert_eq!(
        models["sentence-transformers/paraphrase-multilingual-mpnet-base-v2"]
            .status
            .as_deref(),
        Some("retired")
    );
}

#[test]
fn deepinfra_models_speak_chat_completions_and_its_embedding_models_embed_with_their_prices() {
    let flash = eff(&entry("deepinfra", "deepseek-ai/DeepSeek-V4-Flash-0731"));
    assert_eq!(flash.dialect, DialectId::OpenAiChat);
    assert_eq!(flash.provider.chat().provider, "DeepInfra");
    assert_eq!(
        (
            flash.fields.input_price,
            flash.fields.output_price,
            flash.fields.cache_read_price
        ),
        (Some(dec!(0.06)), Some(dec!(0.18)), Some(dec!(0.015)))
    );
    assert_eq!(
        effort_levels(&flash, DialectId::OpenAiChat),
        ["low", "high", "max"]
    );
    assert_eq!(flash.provider.count_tokens_for(DialectId::OpenAiChat), None);
    let embed = eff(&entry("deepinfra", "Qwen/Qwen3-Embedding-8B"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.01)))
    );
    let models = &snapshot().providers["deepinfra"].models;
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        31
    );
}

#[test]
fn upstage_models_speak_chat_completions_and_its_embedding_models_embed_with_their_prices() {
    let pro = eff(&entry("upstage", "solar-pro4"));
    assert_eq!(pro.dialect, DialectId::OpenAiChat);
    assert_eq!(pro.provider.chat().provider, "Upstage");
    assert_eq!(
        (
            pro.fields.input_price,
            pro.fields.output_price,
            pro.fields.cache_read_price
        ),
        (Some(dec!(0.15)), Some(dec!(0.6)), Some(dec!(0.03)))
    );
    assert_eq!(
        effort_levels(&pro, DialectId::OpenAiChat),
        ["none", "minimal", "low", "medium", "high", "xhigh", "max"]
    );
    assert_eq!(pro.provider.count_tokens_for(DialectId::OpenAiChat), None);
    let embed = eff(&entry("upstage", "solar-embedding-2-query"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.02)))
    );
    let snap = snapshot();
    for retired in [
        "solar-pro3",
        "solar-pro2",
        "solar-mini4",
        "solar-mini",
        "embedding-query",
    ] {
        assert!(entry("upstage", retired).is_deprecated(&snap), "{retired}");
    }
    assert!(!entry("upstage", "solar-mini-4-5").is_deprecated(&snap));
    let models = &snap.providers["upstage"].models;
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        4
    );
}

#[test]
fn novita_ai_models_speak_chat_completions_with_kpmrs_prices_and_its_embedding_models_embed() {
    let flash = eff(&entry("novita-ai", "deepseek/deepseek-v4.1-flash"));
    assert_eq!(flash.dialect, DialectId::OpenAiChat);
    assert_eq!(flash.provider.chat().provider, "Novita AI");
    assert_eq!(
        (
            flash.fields.input_price,
            flash.fields.output_price,
            flash.fields.cache_read_price
        ),
        (Some(dec!(0.3)), Some(dec!(1.2)), Some(dec!(0.006)))
    );
    assert_eq!(
        effort_levels(&flash, DialectId::OpenAiChat),
        ["low", "high", "max"]
    );
    assert_eq!(flash.provider.count_tokens_for(DialectId::OpenAiChat), None);
    let embed = eff(&entry("novita-ai", "baai/bge-m3"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.01)))
    );
    let models = &snapshot().providers["novita-ai"].models;
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        2
    );
}

#[test]
fn volcengine_models_speak_chat_completions_with_their_prices_and_ark_retires_old_versions_on_their_shutdown_day()
 {
    let pro = eff(&entry("volcengine", "doubao-seed-2-1-pro-260915"));
    assert_eq!(pro.dialect, DialectId::OpenAiChat);
    assert_eq!(pro.provider.chat().provider, "Volcengine Ark");
    assert_eq!(pro.provider.api_root(), Some(""));
    assert_eq!(
        (
            pro.fields.input_price,
            pro.fields.output_price,
            pro.fields.cache_read_price
        ),
        (Some(dec!(0.8906)), Some(dec!(4.45302)), Some(dec!(0.17812)))
    );
    assert_eq!(
        effort_levels(&pro, DialectId::OpenAiChat),
        ["none", "minimal", "low", "medium", "high", "xhigh", "max"]
    );
    assert_eq!(pro.provider.count_tokens_for(DialectId::OpenAiChat), None);
    let models = &snapshot().providers["volcengine"].models;
    for old in [
        "deepseek-v4-pro-260425",
        "doubao-seed-2-0-lite-260215",
        "doubao-seed-2-0-mini-260215",
    ] {
        assert_eq!(models[old].status.as_deref(), Some("retired"), "{old}");
    }
    let leaving = &models["doubao-seed-2-0-pro-260215"];
    assert_eq!(leaving.status.as_deref(), Some("deprecated"));
    let lifecycle = leaving.lifecycle.as_ref().unwrap();
    assert_eq!(
        (
            lifecycle.shutdown_on.map(kpmr::day::format),
            lifecycle.replacement.as_deref()
        ),
        (
            Some("2027-01-22".to_owned()),
            Some("doubao-seed-2-1-lite-260915")
        )
    );
    let embedders: Vec<&str> = models
        .iter()
        .filter(|(_, m)| m.kind.as_deref() == Some("embedding"))
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(embedders, ["doubao-embedding-vision-251215"]);
    let vision = eff(&entry("volcengine", "doubao-embedding-vision-251215"));
    assert!(vision.is_embeddings() && vision.provider.embeddings().is_none());
    let mut embed = Request::Embed(EmbedRequest::new("m", vec![EmbedInput::Text("x".into())]));
    assert!(
        prepare(&mut embed, DialectId::OpenAiEmbeddings, &vision).is_err(),
        "Ark embeds only through /embeddings/multimodal, which isn't OpenAI's embeddings format"
    );
}

#[test]
fn ovhcloud_models_speak_chat_completions_under_the_ids_it_serves_and_its_embedding_models_embed() {
    let gpt_oss = eff(&entry("ovhcloud", "gpt-oss-120b"));
    assert_eq!(gpt_oss.dialect, DialectId::OpenAiChat);
    assert_eq!(gpt_oss.provider.chat().provider, "OVHcloud AI Endpoints");
    assert_eq!(
        (gpt_oss.fields.input_price, gpt_oss.fields.output_price),
        (Some(dec!(0.09)), Some(dec!(0.47)))
    );
    assert_eq!(
        effort_levels(&gpt_oss, DialectId::OpenAiChat),
        ["low", "medium", "high"]
    );
    assert_eq!(
        gpt_oss.provider.count_tokens_for(DialectId::OpenAiChat),
        None
    );
    let qwen = eff(&entry("ovhcloud", "Qwen3.8-27B"));
    assert_eq!(
        (qwen.fields.input_price, qwen.fields.output_price),
        (Some(dec!(0.47)), Some(dec!(3.19)))
    );
    assert_eq!(
        effort_levels(&qwen, DialectId::OpenAiChat),
        ["none", "low", "medium", "xhigh"]
    );
    let models = &snapshot().providers["ovhcloud"].models;
    for (id, listed) in [
        ("qwen3guard-gen-0.6b", "Qwen3Guard-Gen-0.6B"),
        ("qwen3.5-9b", "Qwen3.5-9B"),
    ] {
        assert_eq!(models[id].status.as_deref(), Some("deprecated"), "{id}");
        assert_ne!(
            models[listed].status.as_deref(),
            Some("deprecated"),
            "{listed}"
        );
    }
    let embed = eff(&entry("ovhcloud", "Qwen3-Embedding-8B"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.12)))
    );
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        3
    );
}

#[test]
fn stepfun_models_speak_chat_completions_with_their_prices_efforts_and_cache_hits() {
    let step = eff(&entry("stepfun-ai", "step-5-preview"));
    assert_eq!(step.dialect, DialectId::OpenAiChat);
    assert_eq!(step.provider.chat().provider, "StepFun");
    assert_eq!(
        (
            step.fields.input_price,
            step.fields.output_price,
            step.fields.cache_read_price
        ),
        (Some(dec!(1)), Some(dec!(2.7)), Some(dec!(0.1)))
    );
    assert_eq!(
        effort_levels(&step, DialectId::OpenAiChat),
        ["low", "medium", "high"]
    );
    assert_eq!(step.provider.count_tokens_for(DialectId::OpenAiChat), None);
    let flash = eff(&entry("stepfun-ai", "step-3.5-flash-2603"));
    assert_eq!(
        effort_levels(&flash, DialectId::OpenAiChat),
        ["low", "high"]
    );
    let vision = eff(&entry("stepfun-ai", "step-1o-turbo-vision"));
    assert_eq!(
        (
            vision.fields.input_price,
            vision.fields.output_price,
            vision.fields.cache_read_price
        ),
        (Some(dec!(0.36)), Some(dec!(1.15)), Some(dec!(0.07)))
    );
}

#[test]
fn tencent_tokenhub_models_speak_chat_completions_with_tokenhubs_prices_and_efforts_and_its_text_embedders_embed()
 {
    let hy3 = eff(&entry("tencent-tokenhub", "hy3"));
    assert_eq!(hy3.dialect, DialectId::OpenAiChat);
    assert_eq!(hy3.provider.chat().provider, "Tencent TokenHub");
    assert_eq!(
        (
            hy3.fields.input_price,
            hy3.fields.output_price,
            hy3.fields.cache_read_price
        ),
        (
            Some(dec!(0.14843)),
            Some(dec!(0.59374)),
            Some(dec!(0.03711))
        )
    );
    assert_eq!(effort_levels(&hy3, DialectId::OpenAiChat), ["low", "high"]);
    assert_eq!(hy3.provider.count_tokens_for(DialectId::OpenAiChat), None);
    let hy4 = eff(&entry("tencent-tokenhub", "hy4"));
    assert_eq!(effort_levels(&hy4, DialectId::OpenAiChat), ["high"]);
    assert_eq!(
        effort_levels(
            &eff(&entry("tencent-tokenhub", "deepseek-v4-pro")),
            DialectId::OpenAiChat
        ),
        ["low", "high", "max", "none"]
    );
    let embed = eff(&entry("tencent-tokenhub", "kinfra-text-embedding-0.6b"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.07422)))
    );
    let models = &snapshot().providers["tencent-tokenhub"].models;
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        2
    );
    assert_eq!(models["hy3-preview"].status.as_deref(), Some("deprecated"));
}

#[test]
fn amazon_bedrock_sends_claude_as_messages_and_the_models_answering_neither_through_converse() {
    let claude = eff(&entry("amazon-bedrock", "us.anthropic.claude-sonnet-5"));
    assert_eq!(claude.dialect, DialectId::AnthropicMessages);
    assert_eq!(
        claude.fields.egress_dialect,
        Some(DialectId::AnthropicMessages)
    );
    assert_eq!(claude.provider.messages().provider, "Amazon Bedrock");
    assert_eq!(
        (
            claude.fields.input_price,
            claude.fields.output_price,
            claude.fields.cache_read_price,
            claude.fields.cache_write_price
        ),
        (
            Some(dec!(2.2)),
            Some(dec!(11)),
            Some(dec!(0.22)),
            Some(dec!(2.75))
        )
    );
    assert_eq!(
        claude
            .provider
            .count_tokens_for(DialectId::AnthropicMessages),
        None
    );
    let deepseek = eff(&entry("amazon-bedrock", "deepseek.v3.2"));
    assert_eq!(
        (deepseek.dialect, deepseek.fields.egress_dialect),
        (DialectId::OpenAiChat, Some(DialectId::OpenAiChat))
    );
    assert_eq!(
        (deepseek.fields.input_price, deepseek.fields.output_price),
        (Some(dec!(0.62)), Some(dec!(1.85)))
    );
    let gpt = eff(&entry("amazon-bedrock", "global.openai.gpt-6-sol"));
    assert_eq!(gpt.fields.egress_dialect, Some(DialectId::OpenAiChat));
    for converse in [
        "amazon.nova-pro-v1:0",
        "us.meta.llama4-scout-17b-instruct-v1:0",
        "anthropic.claude-sonnet-4-6",
    ] {
        let e = eff(&entry("amazon-bedrock", converse));
        assert_eq!(
            (e.dialect, e.fields.egress_dialect),
            (DialectId::BedrockConverse, Some(DialectId::BedrockConverse)),
            "{converse}"
        );
        assert!(e.fields.input_price.is_some(), "{converse}");
    }
    // Closed-weight GPT models are taken only by an inference profile id.
    let gpt = eff(&entry("amazon-bedrock", "openai.gpt-6-sol"));
    assert_eq!(gpt.fields.egress_dialect, None);
}

#[test]
fn sambanova_models_speak_chat_completions_and_count_tokens_in_messages() {
    let gpt_oss = eff(&entry("sambanova", "gpt-oss-120b"));
    assert_eq!(gpt_oss.dialect, DialectId::OpenAiChat);
    assert_eq!(gpt_oss.provider.chat().provider, "SambaNova");
    assert_eq!(
        (gpt_oss.fields.input_price, gpt_oss.fields.output_price),
        (Some(dec!(0.22)), Some(dec!(0.59)))
    );
    assert_eq!(
        effort_levels(&gpt_oss, DialectId::OpenAiChat),
        ["low", "medium", "high"]
    );
    let glm = eff(&entry("sambanova", "GLM-5.3"));
    assert_eq!(
        (glm.fields.input_price, glm.fields.cache_read_price),
        (Some(dec!(2.8)), Some(dec!(0.14)))
    );
    let provider = gpt_oss.provider.clone();
    assert_eq!(
        provider.count_tokens_for(DialectId::OpenAiChat),
        Some(DialectId::AnthropicMessages)
    );
    let mut sent_as = entry("sambanova", "GLM-5.3");
    sent_as.overrides.egress_dialect = Some(DialectId::AnthropicMessages);
    let messages = eff(&sent_as);
    assert_eq!(messages.dialect, DialectId::AnthropicMessages);
    assert_eq!(
        messages.provider.count_tokens_for(messages.dialect),
        Some(messages.dialect)
    );
}

#[test]
fn standard_compute_models_speak_chat_completions_without_prices_and_smart_routing_is_a_router() {
    let routing = eff(&entry("standardcompute", "standardcompute"));
    assert_eq!(routing.dialect, DialectId::OpenAiChat);
    assert_eq!(routing.provider.chat().provider, "Standard Compute");
    assert_eq!(
        routing.fields.display_name.as_deref(),
        Some("Smart routing")
    );
    assert_eq!(
        routing.provider.count_tokens_for(DialectId::OpenAiChat),
        None
    );
    let models = &snapshot().providers["standardcompute"].models;
    assert!(models["standardcompute"].is_router());
    assert_eq!(models.values().filter(|m| m.is_router()).count(), 1);
    for id in [
        "standardcompute",
        "anthropic/claude-sonnet-5.5",
        "openai/gpt-5.6-luna:eu",
        "z-ai/glm-5.3:us",
    ] {
        let m = eff(&entry("standardcompute", id));
        assert_eq!(
            (
                m.fields.input_price,
                m.fields.output_price,
                m.fields.cache_read_price
            ),
            (None, None, None),
            "{id}: Standard Compute bills a plan, not tokens"
        );
    }
    assert!(models["google/gemini-2.5-pro"].is_deprecated());
}

#[test]
fn workers_ai_embedding_models_embed_through_cloudflare_at_their_neuron_prices() {
    let m3 = eff(&entry("cloudflare-ai-gateway", "@cf/baai/bge-m3"));
    assert!(m3.is_embeddings());
    assert_eq!(
        (m3.dialect, m3.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.011825)))
    );
    assert_eq!(
        m3.provider.embeddings_profile().provider,
        "Cloudflare AI Gateway"
    );
    assert!(!m3.provider.embeddings_profile().dimensions);
    let models = &snapshot().providers["cloudflare-ai-gateway"].models;
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        6
    );
    assert!(!models.contains_key("@cf/google/embeddinggemma-2"));
}

#[test]
fn cloudflare_models_go_out_in_the_format_cloudflare_lists_with_their_efforts_and_prices() {
    let claude = eff(&entry(
        "cloudflare-ai-gateway",
        "anthropic/claude-sonnet-5.5",
    ));
    assert_eq!(claude.dialect, DialectId::AnthropicMessages);
    assert_eq!(
        (claude.fields.input_price, claude.fields.output_price),
        (Some(dec!(2)), Some(dec!(10)))
    );
    let luna = eff(&entry("cloudflare-ai-gateway", "openai/gpt-5.6-luna"));
    assert_eq!(luna.dialect, DialectId::OpenAiResponses);
    let glm = eff(&entry("cloudflare-ai-gateway", "@cf/zai-org/glm-4.7-flash"));
    assert_eq!(glm.dialect, DialectId::OpenAiChat);
    assert_eq!(glm.provider.chat().provider, "Cloudflare AI Gateway");
    assert_eq!(glm.provider.count_tokens_for(DialectId::OpenAiChat), None);
    assert_eq!(
        effort_levels(&glm, DialectId::OpenAiChat),
        ["low", "medium", "high"]
    );
    assert_eq!(
        (glm.fields.input_price, glm.fields.output_price),
        (Some(dec!(0.0605)), Some(dec!(0.4)))
    );
    let qwen = eff(&entry("cloudflare-ai-gateway", "@cf/qwen/qwen3.8-27b"));
    assert_eq!(
        effort_levels(&qwen, DialectId::OpenAiChat),
        ["low", "medium", "xhigh"]
    );
    let snap = snapshot();
    assert!(entry("cloudflare-ai-gateway", "openai/o3-mini").is_deprecated(&snap));
    let scope = glm.provider.built_in().unwrap().account_scope.unwrap();
    assert_eq!(
        scope.base_path("0123456789abcdef0123456789abcdef"),
        "/client/v4/accounts/0123456789abcdef0123456789abcdef/ai/v1"
    );
}

#[test]
fn scaleway_models_speak_chat_completions_and_whisper_is_priced_by_the_minute() {
    let gpt_oss = eff(&entry("scaleway", "gpt-oss-120b"));
    assert_eq!(gpt_oss.dialect, DialectId::OpenAiChat);
    assert_eq!(gpt_oss.provider.chat().provider, "Scaleway");
    assert_eq!(
        effort_levels(&gpt_oss, DialectId::OpenAiChat),
        ["low", "medium", "high"]
    );
    let embed = eff(&entry("scaleway", "bge-multilingual-gemma2"));
    assert_eq!(embed.dialect, DialectId::OpenAiEmbeddings);
    let catalogue = snapshot();
    let whisper = catalogue.model("scaleway", "whisper-large-v3").unwrap();
    let per_unit = &whisper.pricing.as_ref().unwrap().per_unit;
    assert_eq!(per_unit.len(), 1);
    assert_eq!(per_unit[0].usd, dec!(0.0033645));
}

fn decide(questions: Vec<kaeso_kpp::QuestionKind>) -> Request {
    let mut d = kaeso_kpp::DecideRequest::new(
        "m",
        kaeso_kpp::DecisionInput::Text("A refund for order 7".into()),
    );
    for (i, kind) in questions.into_iter().enumerate() {
        d = d.with_question(kaeso_kpp::Question::new(Some(format!("q{i}")), kind));
    }
    Request::Decide(d)
}

fn yes_no() -> kaeso_kpp::QuestionKind {
    kaeso_kpp::QuestionKind::Predicate(kaeso_kpp::Predicate::new(None, None))
}

fn choice(n: usize) -> kaeso_kpp::QuestionKind {
    kaeso_kpp::QuestionKind::Choice(kaeso_kpp::Choice::new(
        (0..n)
            .map(|i| {
                kaeso_kpp::ChoiceOption::new(kaeso_kpp::ChoiceValue::Text(format!("o{i}")), None)
            })
            .collect(),
    ))
}

fn score(n: usize) -> kaeso_kpp::QuestionKind {
    kaeso_kpp::QuestionKind::Score(kaeso_kpp::Score::new(
        (0..n)
            .map(|i| kaeso_kpp::Level::new(Some(format!("l{i}")), None))
            .collect(),
    ))
}

#[test]
fn decision_models_come_from_kpmrs_kind_and_decisions_object() {
    let luna = eff(&entry("openai", "gpt-6-luna"));
    assert!(luna.decides() && !luna.decides_only());
    assert_eq!(luna.dialect, DialectId::OpenAiResponses);
    let gemini = eff(&entry("google", "gemini-decision-1"));
    assert!(gemini.decides() && gemini.decides_only());
    let d = gemini.fields.decisions.as_ref().unwrap();
    assert_eq!(d.max_questions, Some(1000));
    assert!(d.answers("predicate") && !d.answers("box"));
    let chat = eff(&entry("openai", "gpt-5.5"));
    assert!(!chat.decides() && !chat.decides_only());
    let bare = DecisionFields::default();
    assert!(bare.answers("score") && !bare.answers("box"));
    let m: kpmr::Model = serde_json::from_str(r#"{"id": "m", "kind": "decision"}"#).unwrap();
    assert_eq!(
        Fields::from_kpmr(&m).decisions,
        Some(DecisionFields {
            only: true,
            ..DecisionFields::default()
        })
    );
}

#[test]
fn decisions_go_to_the_providers_decisions_api_in_its_own_format() {
    for (provider, model, dialect) in [
        ("openai", "gpt-6-luna", DialectId::OpenAiDecisions),
        ("google", "gemini-decision-1", DialectId::GeminiDecisions),
        ("openrouter", "typesafe/jev-1.14", DialectId::SystemOne),
        ("vercel", "typesafe-ai/jev", DialectId::OpenAiDecisions),
        ("perplexity", "pplx-decider-v1.2", DialectId::SystemOne),
        ("typesafe", "jev-latest", DialectId::SystemOne),
        ("typesafe", "jev-1.13.0", DialectId::SystemOne),
        (
            "cloudflare-ai-gateway",
            "@cf/cloudflare/clef",
            DialectId::SystemOne,
        ),
    ] {
        let e = eff(&entry(provider, model));
        let plan = prepare(&mut decide(vec![yes_no()]), DialectId::SystemOne, &e).unwrap();
        assert_eq!(plan.dialect, dialect, "{provider}/{model}");
    }
}

#[test]
fn decisions_are_refused_where_the_model_or_its_provider_cannot_answer_them() {
    let refused = |provider: &str, model: &str, req: &mut Request| {
        let e = eff(&entry(provider, model));
        let u = prepare(req, DialectId::OpenAiDecisions, &e).unwrap_err();
        (u.capability, u.param, u.message)
    };
    assert_eq!(
        refused("openai", "gpt-5.5", &mut decide(vec![yes_no()])),
        (
            "decisions",
            Some("model"),
            "The model `gpt-5.5` is a generation model; it can't answer decision questions.".into()
        )
    );
    assert_eq!(
        refused("anthropic", "claude-haiku-4-5", &mut decide(vec![yes_no()])).2,
        "Anthropic offers no decisions API Kaeso can call, so `claude-haiku-4-5` can't make decisions."
    );
    assert_eq!(
        refused(
            "cloudflare-ai-gateway",
            "typesafe/jev",
            &mut decide(vec![yes_no()])
        )
        .2,
        "Cloudflare AI Gateway offers no decisions API Kaeso can call, so `typesafe/jev` can't make decisions."
    );
    assert_eq!(
        refused(
            "cloudflare-ai-gateway",
            "@cf/zai-org/glm-4.7-flash",
            &mut decide(vec![yes_no()])
        )
        .2,
        "The model `@cf/zai-org/glm-4.7-flash` is a generation model; it can't answer decision questions."
    );
    assert_eq!(
        refused("openrouter", "openai/gpt-5", &mut decide(vec![yes_no()])).2,
        "The model `openai/gpt-5` is a generation model; it can't answer decision questions."
    );
    assert_eq!(
        refused(
            "google",
            "gemini-decision-1",
            &mut decide(vec![
                yes_no(),
                kaeso_kpp::QuestionKind::Box(kaeso_kpp::BoxQuestion::new())
            ])
        ),
        (
            "question type",
            Some("questions"),
            "The model `gemini-decision-1` does not answer box questions.".into()
        )
    );
    assert_eq!(
        refused(
            "typesafe",
            "jev-1.13.0",
            &mut decide(vec![
                yes_no(),
                kaeso_kpp::QuestionKind::Box(kaeso_kpp::BoxQuestion::new())
            ])
        )
        .2,
        "The model `jev-1.13.0` does not answer box questions."
    );
    let mut boxed = decide(vec![kaeso_kpp::QuestionKind::Box(
        kaeso_kpp::BoxQuestion::new(),
    )]);
    assert!(
        prepare(
            &mut boxed,
            DialectId::SystemOne,
            &eff(&entry("typesafe", "jev-1.14.0"))
        )
        .is_ok()
    );
    let mut many = decide((0..401).map(|_| yes_no()).collect());
    assert_eq!(
        refused("openai", "gpt-6-luna", &mut many).2,
        "The model `gpt-6-luna` answers at most 400 questions per request."
    );
    assert_eq!(
        refused(
            "perplexity",
            "pplx-decider-v1.2",
            &mut decide(vec![choice(256)])
        )
        .2,
        "The model `pplx-decider-v1.2` takes at most 255 options per choice question."
    );
    assert_eq!(
        refused("openai", "gpt-6-luna", &mut decide(vec![score(11)])).2,
        "The model `gpt-6-luna` takes at most 10 levels per score question."
    );
    let image = kaeso_kpp::Block::image(Source::base64("image/png", "AA==").unwrap());
    let mut with_image = decide(vec![yes_no()]);
    if let Request::Decide(d) = &mut with_image {
        d.input = kaeso_kpp::DecisionInput::Messages(vec![Message::new(Role::User, vec![image])]);
    }
    let mut text_only = eff(&entry("google", "gemini-decision-1"));
    text_only.fields.input_modalities = Some(vec!["text".into()]);
    let u = prepare(&mut with_image.clone(), DialectId::SystemOne, &text_only).unwrap_err();
    assert_eq!(
        (u.param, u.message.as_str()),
        (
            Some("state"),
            "The model `gemini-decision-1` does not accept images."
        )
    );
    let mut one_image = eff(&entry("google", "gemini-decision-1"));
    one_image.fields.decisions.as_mut().unwrap().max_images = Some(0);
    let u = prepare(&mut with_image, DialectId::GeminiDecisions, &one_image).unwrap_err();
    assert_eq!(
        (u.param, u.message.as_str()),
        (
            Some("input"),
            "The model `gemini-decision-1` takes at most 0 images per request."
        )
    );
}

#[test]
fn a_decision_only_model_refuses_chat_token_counts_and_embeddings() {
    let gemini = eff(&entry("google", "gemini-decision-1"));
    let message = "The model `gemini-decision-1` is a decision model; send it to `/v1/decisions` or `/v1/systemone`.";
    for mut req in [
        Request::Generate(user_request()),
        Request::CountTokens(user_request()),
        Request::Embed(EmbedRequest::new("m", vec![EmbedInput::Text("a".into())])),
    ] {
        let u = prepare(&mut req, DialectId::OpenAiChat, &gemini).unwrap_err();
        assert_eq!((u.param, u.message.as_str()), (Some("model"), message));
    }
    let jev = eff(&entry("typesafe", "jev-latest"));
    assert_eq!(jev.dialect, DialectId::SystemOne);
    let u = prepare(
        &mut Request::Generate(user_request()),
        DialectId::AnthropicMessages,
        &jev,
    )
    .unwrap_err();
    assert_eq!(
        u.message,
        "The model `jev-latest` is a decision model; send it to `/v1/decisions` or `/v1/systemone`."
    );
    let luna = eff(&entry("openai", "gpt-6-luna"));
    assert!(
        prepare(
            &mut Request::Generate(user_request()),
            DialectId::OpenAiResponses,
            &luna
        )
        .is_ok()
    );
}

#[test]
fn decisions_are_set_by_hand_only_where_the_provider_has_a_decisions_api() {
    let openrouter: ProviderRef = provider::provider("openrouter").unwrap().into();
    let anthropic: ProviderRef = provider::provider("anthropic").unwrap().into();
    let with = |d: DecisionFields| Fields {
        decisions: Some(d),
        ..Fields::default()
    };
    let only = DecisionFields {
        only: true,
        question_types: Some(vec!["choice".into(), "box".into()]),
        max_questions: Some(64),
        ..DecisionFields::default()
    };
    assert!(with(only.clone()).validate(&openrouter).is_ok());
    let off = ProviderRef::Custom(std::sync::Arc::new(custom_provider(
        "my-vllm",
        DialectId::OpenAiChat,
    )));
    assert_eq!(
        with(only.clone()).validate(&off).unwrap_err().message,
        "The custom provider `my-vllm` has no decisions API turned on; turn it on first."
    );
    let mut draft = custom_provider("my-vllm", DialectId::OpenAiChat).draft();
    draft.media = vec![crate::providers::MediaApi::Decisions];
    let on = ProviderRef::Custom(std::sync::Arc::new(
        crate::providers::CustomProvider::new(draft).unwrap(),
    ));
    assert!(with(only.clone()).validate(&on).is_ok());
    let e = with(only.clone()).validate(&anthropic).unwrap_err();
    assert_eq!(
        (e.field.as_str(), e.message.as_str()),
        (
            "decisions",
            "Anthropic offers no decisions API Kaeso can call; remove `decisions`."
        )
    );
    for (bad, message) in [
        (
            DecisionFields {
                question_types: Some(vec!["extract".into()]),
                ..DecisionFields::default()
            },
            "`extract` is not one of predicate, choice, score, box.",
        ),
        (
            DecisionFields {
                question_types: Some(vec![]),
                ..DecisionFields::default()
            },
            "`decisions.question_types` must list at least one type.",
        ),
        (
            DecisionFields {
                max_levels: Some(0),
                ..DecisionFields::default()
            },
            "The limits in `decisions` must be positive.",
        ),
    ] {
        assert_eq!(
            with(bad).validate(&openrouter).unwrap_err().message,
            message
        );
    }
    let mut patched = Fields::default();
    patched
        .patch(
            serde_json::json!({"decisions": {"only": true, "max_options": 26}})
                .as_object()
                .unwrap(),
        )
        .unwrap();
    assert_eq!(patched.decisions.as_ref().unwrap().max_options, Some(26));
    assert_eq!(patched.set_names(), ["decisions"]);
    let custom = Fields {
        input_modalities: Some(vec!["text".into()]),
        input_price: Some(dec!(0.042)),
        ..with(only)
    };
    assert!(custom.validate_custom().is_ok());
    let e = Fields {
        input_price: None,
        ..custom
    }
    .validate_custom()
    .unwrap_err();
    assert_eq!(e.message, "A custom model needs input_price.");
}

#[test]
fn a_custom_realtime_model_priced_by_its_session_needs_no_token_prices() {
    let live = Fields {
        input_modalities: Some(vec!["text".into(), "audio".into()]),
        output_modalities: Some(vec!["text".into(), "audio".into()]),
        context_limit: Some(32_000),
        output_limit: Some(4_096),
        egress_dialect: Some(DialectId::OpenAiResponses),
        unit_prices: Some(vec![UnitPrice {
            per: "second".into(),
            of: "session".into(),
            usd: dec!(0.0008334),
            ..UnitPrice::default()
        }]),
        ..Fields::default()
    };
    assert!(live.validate_custom().is_ok());
    let per_output_second = Fields {
        unit_prices: Some(vec![UnitPrice {
            per: "second".into(),
            of: "output".into(),
            usd: dec!(0.0008334),
            ..UnitPrice::default()
        }]),
        ..live
    };
    assert_eq!(
        per_output_second.validate_custom().unwrap_err().message,
        "A custom model needs input_price, output_price."
    );
}

#[test]
fn venice_models_speak_chat_completions_with_venices_prices_and_efforts_and_its_embedders_embed() {
    let glm = eff(&entry("venice", "zai-org-glm-5-2"));
    assert_eq!(glm.dialect, DialectId::OpenAiChat);
    assert_eq!(glm.provider.chat().provider, "Venice");
    assert_eq!(
        (
            glm.fields.input_price,
            glm.fields.output_price,
            glm.fields.cache_read_price
        ),
        (Some(dec!(1.4)), Some(dec!(4.4)), Some(dec!(0.26)))
    );
    assert_eq!(
        effort_levels(&glm, DialectId::OpenAiChat),
        ["none", "high", "max"]
    );
    assert_eq!(glm.provider.count_tokens_for(DialectId::OpenAiChat), None);
    let embed = eff(&entry("venice", "text-embedding-qwen3-0-6b"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.0125)))
    );
    let models = &snapshot().providers["venice"].models;
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        9
    );
}

#[test]
fn azure_models_speak_chat_completions_at_global_standard_prices_and_its_embedding_models_embed() {
    let gpt = eff(&entry("azure", "gpt-5"));
    assert_eq!(gpt.dialect, DialectId::OpenAiChat);
    assert_eq!(gpt.provider.chat().provider, "Azure");
    assert_eq!(
        (
            gpt.fields.input_price,
            gpt.fields.output_price,
            gpt.fields.cache_read_price
        ),
        (Some(dec!(1.25)), Some(dec!(10)), Some(dec!(0.125)))
    );
    assert_eq!(
        effort_levels(&gpt, DialectId::OpenAiChat),
        ["minimal", "low", "medium", "high"]
    );
    assert_eq!(gpt.provider.count_tokens_for(DialectId::OpenAiChat), None);
    assert_eq!(
        gpt.sent_model(),
        "gpt-5",
        "a deployment named like the model"
    );
    let embed = eff(&entry("azure", "text-embedding-3-small"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.02)))
    );
}

#[test]
fn a_provider_model_id_is_sent_in_place_of_the_model_id_and_has_no_spaces() {
    let mut e = entry("azure", "gpt-5");
    e.overrides.upstream_model = Some("gpt5-prod".into());
    assert_eq!(eff(&e).sent_model(), "gpt5-prod");
    let azure = ProviderRef::from(crate::provider::provider("azure").unwrap());
    for bad in ["", "gpt 5", "gpt\t5", &"a".repeat(257)] {
        let fields = Fields {
            upstream_model: Some(bad.to_owned()),
            ..Fields::default()
        };
        assert_eq!(
            fields.validate(&azure).unwrap_err().field,
            "upstream_model",
            "{bad:?}"
        );
    }
    let fields = Fields {
        upstream_model: Some("gpt-5.1_prod:eu".into()),
        ..Fields::default()
    };
    assert!(fields.validate(&azure).is_ok());
}

#[test]
fn anthropic_and_openai_models_price_their_web_searches() {
    for (provider, model) in [("anthropic", "claude-sonnet-5-5"), ("openai", "gpt-5.5")] {
        let fields = eff(&entry(provider, model)).fields;
        let search = fields
            .unit_prices
            .iter()
            .flatten()
            .find(|u| u.per == "search")
            .unwrap_or_else(|| panic!("{provider}/{model} has no price per search"));
        assert_eq!((search.usd, search.of.as_str()), (dec!(0.01), "input"));
    }
}

#[test]
fn voyage_embedders_embed_and_its_rerankers_rerank_at_voyages_prices() {
    let embed = eff(&entry("voyage", "voyage-4-lite"));
    assert!(embed.is_embeddings() && !embed.is_rerank());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.02)))
    );
    assert_eq!(embed.provider.embeddings_profile().provider, "Voyage AI");
    let rerank = eff(&entry("voyage", "rerank-3"));
    assert!(rerank.is_rerank() && !rerank.is_embeddings());
    assert_eq!(
        (rerank.dialect, rerank.fields.input_price),
        (DialectId::VoyageRerank, Some(dec!(0.05)))
    );
    let docs = vec![kaeso_kpp::RerankDocument::new("a")];
    let mut req = Request::Rerank(kaeso_kpp::RerankRequest::new("m", "q", docs));
    let plan = prepare(&mut req, DialectId::CohereRerank, &rerank).unwrap();
    assert_eq!(plan.dialect, DialectId::VoyageRerank);
    let mut chat = Request::Generate(user(vec![Block::text("hi")]));
    assert!(prepare(&mut chat, DialectId::OpenAiChat, &embed).is_err());
    let models = &snapshot().providers["voyage"].models;
    let count = |kind: &str| {
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some(kind))
            .count()
    };
    assert_eq!((count("embedding"), count("reranking")), (26, 8));
}

#[test]
fn jina_embedders_embed_and_its_rerankers_rerank_at_jinas_prices() {
    let embed = eff(&entry("jina", "jina-embeddings-v5-text-nano"));
    assert!(embed.is_embeddings() && !embed.is_rerank());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.02)))
    );
    assert_eq!(embed.provider.embeddings_profile().provider, "Jina AI");
    let rerank = eff(&entry("jina", "jina-reranker-v3.5"));
    assert!(rerank.is_rerank());
    assert_eq!(
        (rerank.dialect, rerank.fields.input_price),
        (DialectId::JinaRerank, Some(dec!(0.05)))
    );
    // ColBERT models embed one vector per token, so KPMR lists them as rerankers.
    assert!(eff(&entry("jina", "jina-colbert-v2")).is_rerank());
    let docs = vec![kaeso_kpp::RerankDocument::new("a")];
    let mut req = Request::Rerank(kaeso_kpp::RerankRequest::new("m", "q", docs));
    let plan = prepare(&mut req, DialectId::CohereRerank, &rerank).unwrap();
    assert_eq!(plan.dialect, DialectId::JinaRerank);
    let models = &snapshot().providers["jina"].models;
    let count = |kind: &str| {
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some(kind))
            .count()
    };
    assert_eq!((count("embedding"), count("reranking")), (18, 9));
}

#[test]
fn fal_models_are_priced_per_megapixel_image_and_second_at_their_defaults() {
    use crate::cost::{MediaUnits, media_cost};
    assert_eq!(snapshot().providers["fal"].models.len(), 10);
    let flux = eff(&entry("fal", "fal-ai/flux/dev"));
    assert_eq!(flux.dialect, DialectId::Fal);
    let one_megapixel = MediaUnits {
        output_images: 2,
        output_pixels: Some(1_000_000),
        ..MediaUnits::default()
    };
    assert_eq!(media_cost(&one_megapixel, &flux.fields), dec!(0.05));
    let seedream = eff(&entry("fal", "bytedance/seedream/v5.5/text-to-image"));
    let images = |size: Option<&str>| MediaUnits {
        output_images: 2,
        size: size.map(str::to_owned),
        ..MediaUnits::default()
    };
    assert_eq!(
        media_cost(&images(Some("1024x1024")), &seedream.fields),
        dec!(0.06)
    );
    assert_eq!(
        media_cost(&images(Some("2048x2048")), &seedream.fields),
        dec!(0.081)
    );
    assert_eq!(media_cost(&images(None), &seedream.fields), dec!(0.081));
    let clip = |resolution: Option<&str>, audio: Option<bool>| MediaUnits {
        output_videos: 1,
        output_ms: 8000,
        resolution: resolution.map(str::to_owned),
        audio,
        ..MediaUnits::default()
    };
    let veo = eff(&entry("fal", "fal-ai/veo3.1"));
    assert_eq!(veo.dialect, DialectId::Fal);
    assert_eq!(media_cost(&clip(None, None), &veo.fields), dec!(3.2));
    assert_eq!(
        media_cost(&clip(Some("1080p"), Some(true)), &veo.fields),
        dec!(3.2)
    );
    assert_eq!(
        media_cost(&clip(Some("720p"), Some(false)), &veo.fields),
        dec!(1.6)
    );
    assert_eq!(
        media_cost(&clip(Some("2160p"), None), &veo.fields),
        dec!(4.8)
    );
    let kling = eff(&entry("fal", "kling/v4/text-to-video"));
    assert_eq!(media_cost(&clip(None, None), &kling.fields), dec!(1.88));
    assert_eq!(
        media_cost(&clip(Some("720p"), None), &kling.fields),
        dec!(1.256)
    );
    let wan = eff(&entry("fal", "alibaba/wan-3.0/image-to-video"));
    assert_eq!(media_cost(&clip(None, Some(true)), &wan.fields), dec!(1.6));
    assert_eq!(
        media_cost(&clip(Some("480p"), None), &wan.fields),
        dec!(0.4)
    );
}

#[test]
fn replicate_models_are_priced_per_output_image_and_second() {
    use crate::cost::{MediaUnits, media_cost};
    assert_eq!(snapshot().providers["replicate"].models.len(), 7);
    let images = |n: u64, resolution: Option<&str>| MediaUnits {
        output_images: n,
        resolution: resolution.map(str::to_owned),
        ..MediaUnits::default()
    };
    let schnell = eff(&entry("replicate", "black-forest-labs/flux-schnell"));
    assert_eq!(schnell.dialect, DialectId::Replicate);
    assert_eq!(media_cost(&images(4, None), &schnell.fields), dec!(0.012));
    let nano = eff(&entry("replicate", "google/nano-banana-pro"));
    assert_eq!(media_cost(&images(1, None), &nano.fields), dec!(0.15));
    assert_eq!(media_cost(&images(1, Some("2K")), &nano.fields), dec!(0.15));
    assert_eq!(media_cost(&images(1, Some("4K")), &nano.fields), dec!(0.3));
    let clip = |audio: Option<bool>| MediaUnits {
        output_videos: 1,
        output_ms: 8000,
        audio,
        ..MediaUnits::default()
    };
    let veo = eff(&entry("replicate", "google/veo-3.1"));
    assert_eq!(veo.dialect, DialectId::Replicate);
    assert_eq!(media_cost(&clip(None), &veo.fields), dec!(3.2));
    assert_eq!(media_cost(&clip(Some(false)), &veo.fields), dec!(1.6));
    let kling = eff(&entry("replicate", "kwaivgi/kling-v2.5-turbo-pro"));
    assert_eq!(media_cost(&clip(None), &kling.fields), dec!(0.56));
}

#[test]
fn cartesia_models_are_priced_per_character_and_per_minute_of_audio() {
    use crate::cost::{MediaUnits, media_cost};
    assert_eq!(snapshot().providers["cartesia"].models.len(), 4);
    let sonic = eff(&entry("cartesia", "sonic-3.6"));
    assert_eq!(sonic.dialect, DialectId::Cartesia);
    let spoken = MediaUnits {
        characters: 1000,
        ..MediaUnits::default()
    };
    assert_eq!(media_cost(&spoken, &sonic.fields), dec!(0.065));
    let ink = eff(&entry("cartesia", "ink-whisper"));
    assert_eq!(ink.dialect, DialectId::Cartesia);
    let heard = MediaUnits {
        input_ms: 120_000,
        ..MediaUnits::default()
    };
    assert_eq!(media_cost(&heard, &ink.fields), dec!(0.0039));
}

#[test]
fn qianfan_models_speak_chat_completions_at_qianfans_prices_and_its_embedders_embed() {
    let ernie = eff(&entry("qianfan", "ernie-5.1"));
    assert_eq!(ernie.dialect, DialectId::OpenAiChat);
    assert_eq!(ernie.provider.chat().provider, "Baidu Qianfan");
    assert_eq!(
        (ernie.fields.input_price, ernie.fields.output_price),
        (Some(dec!(0.59374)), Some(dec!(2.67181)))
    );
    let embed = eff(&entry("qianfan", "embedding-v1"));
    assert!(embed.is_embeddings());
    assert_eq!(
        (embed.dialect, embed.fields.input_price),
        (DialectId::OpenAiEmbeddings, Some(dec!(0.07422)))
    );
    let models = &snapshot().providers["qianfan"].models;
    assert_eq!(
        models
            .values()
            .filter(|m| m.kind.as_deref() == Some("embedding"))
            .count(),
        7
    );
}

#[test]
fn assemblyai_transcribes_through_its_sync_api_per_minute_of_audio() {
    use crate::cost::{MediaUnits, media_cost};
    assert_eq!(snapshot().providers["assemblyai"].models.len(), 1);
    let u = eff(&entry("assemblyai", "universal-3-6-pro"));
    assert_eq!(u.dialect, DialectId::AssemblyAi);
    let heard = MediaUnits {
        input_ms: 120_000,
        ..MediaUnits::default()
    };
    assert_eq!(media_cost(&heard, &u.fields), dec!(0.01));
}

#[test]
fn openrouter_reasoning_object_follows_clamping_left_out_and_refusals() {
    let decode_chat = |reasoning: serde_json::Value| {
        let body = serde_json::json!({
            "model": "m",
            "messages": [{"role": "user", "content": "hi"}],
            "reasoning": reasoning
        });
        kaeso_codecs::dispatch::decode_request(
            DialectId::OpenAiChat,
            kaeso_kpp::RequestKind::Generate,
            body.to_string().as_bytes(),
            &kaeso_codecs::HeaderList::new(),
        )
        .unwrap()
    };

    let gemini_flash = eff(&entry("google", "gemini-3.5-flash"));
    let mut req = decode_chat(serde_json::json!({"effort": "max"}));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &gemini_flash).unwrap();
    assert_eq!(plan.adapted, ["reasoning.effort"]);
    let Request::Generate(g) = &req else { panic!() };
    assert_eq!(
        g.reasoning.as_ref().unwrap().effort,
        Some(ReasoningEffort::High)
    );

    let non_reasoning = eff(&entry("cohere", "command-a-03-2025"));
    let mut req = decode_chat(serde_json::json!({"effort": "max"}));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &non_reasoning).unwrap();
    assert_eq!(plan.left_out, ["reasoning.effort"]);
    let Request::Generate(g) = &req else { panic!() };
    assert!(g.reasoning.is_none());

    let mut req = decode_chat(serde_json::json!({"effort": "max", "exclude": true}));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &non_reasoning).unwrap();
    assert_eq!(plan.left_out, ["reasoning.effort"]);
    let Request::Generate(g) = &req else { panic!() };
    let r = g.reasoning.as_ref().unwrap();
    assert!(r.exclude && r.effort.is_none());

    // Review fix #2: `enabled: true` left out for a non-reasoning model stays omitted on `with_reasoning_object()`.
    let mut req = decode_chat(serde_json::json!({"enabled": true, "exclude": true}));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &non_reasoning).unwrap();
    assert_eq!(plan.left_out, ["reasoning"]);
    let mut or_ctx = kaeso_codecs::EgressCtx::new(&req).with_chat_profile(
        kaeso_codecs::openai_chat::ChatProfile::compatible("OpenRouter").with_reasoning_object(),
    );
    let encoded: serde_json::Value = serde_json::from_slice(
        &<kaeso_codecs::openai_chat::OpenAiChat as kaeso_codecs::Codec>::encode_request(
            &req,
            &mut or_ctx,
        )
        .unwrap()
        .body,
    )
    .unwrap();
    assert_eq!(encoded["reasoning"], serde_json::json!({"exclude": true}));

    let mut req = decode_chat(serde_json::json!({"exclude": true}));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &non_reasoning).unwrap();
    assert!(plan.left_out.is_empty() && plan.adapted.is_empty());

    let mut req = decode_chat(serde_json::json!({"max_tokens": 2048}));
    let err = prepare(&mut req, DialectId::OpenAiChat, &non_reasoning).unwrap_err();
    assert_eq!(err.param, Some("reasoning"));

    let cohere_reasoning = eff(&entry("cohere", "command-a-reasoning-08-2025"));
    let mut req = decode_chat(serde_json::json!({"max_tokens": 2048}));
    let err = prepare(&mut req, DialectId::OpenAiChat, &cohere_reasoning).unwrap_err();
    assert_eq!(err.param, Some("reasoning.max_tokens"));

    let claude_haiku = eff(&entry("anthropic", "claude-haiku-4-5"));
    let mut req = decode_chat(serde_json::json!({"enabled": true}));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &claude_haiku).unwrap();
    assert_eq!(plan.adapted, ["reasoning"]);
    let Request::Generate(g) = &req else { panic!() };
    let r = g.reasoning.as_ref().unwrap();
    assert_eq!(
        (r.mode.clone(), r.budget_tokens),
        (Some(ReasoningMode::Enabled), Some(8_192))
    );

    let claude_5 = eff(&entry("anthropic", "claude-sonnet-5-5"));
    let mut req = decode_chat(serde_json::json!({"max_tokens": 8192}));
    let plan = prepare(&mut req, DialectId::OpenAiChat, &claude_5).unwrap();
    assert_eq!(plan.adapted, ["reasoning"]);
    let Request::Generate(g) = &req else { panic!() };
    let r = g.reasoning.as_ref().unwrap();
    assert_eq!(
        (r.mode.clone(), r.effort.clone(), r.budget_tokens),
        (
            Some(ReasoningMode::Adaptive),
            Some(ReasoningEffort::Medium),
            None
        )
    );
}

#[test]
fn a_model_a_best_step_measures_is_measured_under_every_name_that_calls_it() {
    let target = entry("openai", "gpt-4o-mini");
    let mut line = entry("openai", "gpt-small-latest");
    line.target = Some("gpt-4o-mini".into());
    let other = entry("anthropic", "claude-haiku-4-5");
    let busy = entry("openai", "gpt-4o");
    let branch = |id: Uuid| serde_json::json!({ "step": { "type": "model", "model": CatalogueModelId::from_uuid(id) } });
    let route = |by: &str, a: Uuid, b: Uuid| -> Step {
        serde_json::from_value(
            serde_json::json!({ "type": "best", "by": by, "branches": [branch(a), branch(b)] }),
        )
        .unwrap()
    };
    let catalogue = Catalogue::new(
        vec![target.clone(), line.clone(), other.clone(), busy.clone()],
        vec![
            Alias {
                id: Uuid::now_v7(),
                name: "fast".into(),
                route: route("latency", line.id, other.id),
            },
            Alias {
                id: Uuid::now_v7(),
                name: "idle".into(),
                route: route("least_busy", busy.id, other.id),
            },
        ],
    );
    assert!(catalogue.measured(&line));
    assert!(
        catalogue.measured(&target),
        "requests that name the line's model add to the line's numbers"
    );
    assert!(catalogue.measured(&other));
    assert!(
        !catalogue.measured(&busy),
        "least_busy counts requests in flight, not measurements"
    );
}

fn unknown_modalities() -> kpmr::Catalogue {
    let model = |id: &str, kind: &str| {
        format!(
            r#""{id}":{{"id":"{id}","kind":"{kind}","modalities":{{"input":[],"output":[]}},"capabilities":{{"tool_call":true}}}}"#
        )
    };
    let models = [
        model("claude-opus-5-5", "generation"),
        model("flux-2-pro", "image"),
        model("whisper-large-v4", "transcription"),
        model("decide-1", "decision"),
    ]
    .join(",");
    let json = catalogue(&format!(
        r#"{{"openai":{{"id":"openai","models":{{{models}}}}}}}"#
    ));
    kpmr::parse(&json, &crate::provider::known_ids())
        .unwrap()
        .catalogue
}

#[test]
fn empty_modality_lists_from_kpmr_are_unknown_except_a_decision_models_output() {
    let snapshot = unknown_modalities();
    let of = |model: &str| {
        effective(&entry("openai", model), &snapshot, &OrgProviders::default()).unwrap()
    };
    let claude = of("claude-opus-5-5");
    assert_eq!(claude.fields.input_modalities, None);
    assert_eq!(claude.fields.output_modalities, None);
    let image = Block::image(Source::base64("image/png", "AA==").unwrap());
    let pdf = Block::Document(DocumentBlock::new(
        Source::base64("application/pdf", "JVBERi0=").unwrap(),
    ));
    let audio = Block::audio(Source::base64("audio/wav", "UklGRg==").unwrap());
    let video = Block::video(Source::Url("https://example.com/clip.mp4".into()));
    for blocks in [
        vec![Block::text("Hi")],
        vec![Block::text("What is this?"), image],
        vec![pdf],
        vec![audio],
        vec![video],
    ] {
        check(user(blocks), DialectId::OpenAiChat, &claude)
            .unwrap_or_else(|m| panic!("unknown modalities forward the request: {m}"));
    }
    for modality in ["image", "pdf", "audio", "video"] {
        assert!(claude.accepts(modality), "{modality}");
    }

    let mut draw = Request::Image(
        kaeso_kpp::ImageRequest::new("m", kaeso_kpp::ImageOperation::Edit)
            .with_prompt("A hat")
            .with_image(kaeso_kpp::ImageInput::new(
                Source::base64("image/png", "AA==").unwrap(),
            )),
    );
    prepare(&mut draw, DialectId::OpenAiImages, &of("flux-2-pro"))
        .unwrap_or_else(|u| panic!("an image model of unknown modalities draws: {}", u.message));

    let mut transcribe = Request::Transcription(kaeso_kpp::TranscriptionRequest::new(
        "m",
        kaeso_kpp::TranscriptionOperation::Transcribe,
        kaeso_kpp::AudioInput::new(Source::Url("https://example.com/memo.wav".into())),
    ));
    prepare(
        &mut transcribe,
        DialectId::OpenAiTranscriptions,
        &of("whisper-large-v4"),
    )
    .unwrap_or_else(|u| {
        panic!(
            "a transcription model of unknown modalities transcribes: {}",
            u.message
        )
    });

    let decides = of("decide-1");
    assert_eq!(decides.fields.input_modalities, None);
    assert_eq!(decides.fields.output_modalities, Some(Vec::new()));
    assert_eq!(
        check(
            user(vec![Block::text("Hi")]),
            DialectId::OpenAiChat,
            &decides
        )
        .unwrap_err(),
        "The model `decide-1` is a decision model; send it to `/v1/decisions` or `/v1/systemone`."
    );
}

#[test]
fn a_model_is_free_when_every_price_it_names_is_zero_and_it_names_one() {
    let fields = |v: serde_json::Value| serde_json::from_value::<Fields>(v).unwrap();
    for (prices, free) in [
        (
            serde_json::json!({ "input_price": "0", "output_price": "0.000" }),
            true,
        ),
        (serde_json::json!({ "input_price": "0" }), true),
        (serde_json::json!({}), false),
        (
            serde_json::json!({ "input_price": "0", "output_price": "0.01" }),
            false,
        ),
        (
            serde_json::json!({ "input_price": "0", "output_price": "0", "cache_read_price": "0.1" }),
            false,
        ),
        (
            serde_json::json!({ "unit_prices": [{ "per": "image", "of": "output", "usd": "0" }] }),
            true,
        ),
        (
            serde_json::json!({ "input_price": "0", "unit_prices": [{ "per": "image", "of": "output", "usd": "0.04" }] }),
            false,
        ),
        (
            serde_json::json!({ "input_price": "0", "price_tiers": [{ "context_above": 200000, "input_price": "1" }] }),
            false,
        ),
    ] {
        assert_eq!(fields(prices.clone()).is_free(), free, "{prices}");
    }
}
