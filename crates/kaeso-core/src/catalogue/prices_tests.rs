use rust_decimal_macros::dec;
use time::macros::datetime;

use super::*;
use crate::catalogue::{PriceTier, UnitPrice};

fn listed() -> Fields {
    Fields {
        display_name: Some("Listed".into()),
        context_limit: Some(400_000),
        input_price: Some(dec!(2.50)),
        output_price: Some(dec!(10)),
        cache_read_price: Some(dec!(0.25)),
        cache_write_price: Some(dec!(3.125)),
        cache_write_1h_price: Some(dec!(5)),
        price_tiers: Some(vec![PriceTier {
            context_above: 272_000,
            input_price: Some(dec!(5)),
            output_price: Some(dec!(20)),
            cache_read_price: Some(dec!(0.5)),
            cache_write_price: None,
            cache_write_1h_price: None,
        }]),
        input_image_price: Some(dec!(8)),
        output_image_price: Some(dec!(30)),
        reasoning_price: Some(dec!(12)),
        unit_prices: Some(vec![UnitPrice {
            per: "search".into(),
            of: "input".into(),
            usd: dec!(0.01),
            ..UnitPrice::default()
        }]),
        ..Fields::default()
    }
}

fn version(at: OffsetDateTime) -> PriceVersion {
    PriceVersion {
        id: Uuid::now_v7(),
        starts_at: at,
        prices: None,
        percent: None,
        removed: false,
    }
}

const T0: OffsetDateTime = datetime!(2027-01-01 00:00 UTC);
const T1: OffsetDateTime = datetime!(2027-02-01 00:00 UTC);

fn same(f: Fields) -> Fields {
    f
}

#[test]
fn without_a_project_price_the_catalogue_price_holds() {
    let (fields, origin) = apply(listed(), InForce::default(), same);
    assert_eq!(fields, listed());
    assert_eq!(origin, PriceOrigin::default());
    assert_eq!(origin.source, PriceSource::Kpmr);
}

#[test]
fn a_model_price_replaces_the_prices_it_names_and_turns_the_lists_long_prompt_prices_off() {
    let v = PriceVersion {
        prices: Some(Fields {
            input_price: Some(dec!(2)),
            output_price: Some(dec!(8)),
            ..Fields::default()
        }),
        ..version(T0)
    };
    let (fields, origin) = apply(
        listed(),
        InForce {
            model: Some(&v),
            provider: None,
        },
        same,
    );
    assert_eq!(fields.input_price, Some(dec!(2)));
    assert_eq!(fields.output_price, Some(dec!(8)));
    assert_eq!(fields.cache_read_price, Some(dec!(0.25)), "left as listed");
    assert_eq!(
        fields.price_tiers, None,
        "a negotiated price holds for long prompts"
    );
    assert_eq!(
        fields.cache_write_1h_price, None,
        "twice the negotiated input price"
    );
    assert_eq!(fields.input_image_price, None);
    assert_eq!(
        fields.unit_prices,
        listed().unit_prices,
        "a web search is billed on top of the tokens"
    );
    assert_eq!(fields.display_name.as_deref(), Some("Listed"));
    assert_eq!(fields.context_limit, Some(400_000));
    assert_eq!(
        origin,
        PriceOrigin {
            source: PriceSource::Project,
            version: Some(v.id),
            share: None,
        }
    );
}

#[test]
fn a_provider_percentage_scales_every_price_of_the_list() {
    let v = PriceVersion {
        percent: Some(dec!(80)),
        ..version(T0)
    };
    let (fields, origin) = apply(
        listed(),
        InForce {
            model: None,
            provider: Some(&v),
        },
        same,
    );
    assert_eq!(fields.input_price, Some(dec!(2.000)));
    assert_eq!(fields.output_price, Some(dec!(8.0)));
    assert_eq!(fields.cache_read_price, Some(dec!(0.200)));
    assert_eq!(fields.cache_write_price, Some(dec!(2.5000)));
    assert_eq!(fields.cache_write_1h_price, Some(dec!(4.0)));
    assert_eq!(fields.input_image_price, Some(dec!(6.4)));
    assert_eq!(fields.output_image_price, Some(dec!(24.0)));
    assert_eq!(fields.reasoning_price, Some(dec!(9.6)));
    let tier = &fields.price_tiers.as_ref().unwrap()[0];
    assert_eq!(
        (tier.input_price, tier.output_price, tier.cache_read_price),
        (Some(dec!(4.0)), Some(dec!(16.0)), Some(dec!(0.40)))
    );
    assert_eq!(fields.unit_prices.as_ref().unwrap()[0].usd, dec!(0.008));
    assert_eq!(origin.share, Some(dec!(0.8)));
    assert_eq!(origin.version, Some(v.id));
}

#[test]
fn the_models_own_prices_win_then_its_percentage_then_the_providers() {
    let provider = PriceVersion {
        percent: Some(dec!(50)),
        ..version(T0)
    };
    let model = PriceVersion {
        prices: Some(Fields {
            output_price: Some(dec!(9)),
            ..Fields::default()
        }),
        percent: Some(dec!(90)),
        ..version(T0)
    };
    let (fields, origin) = apply(
        listed(),
        InForce {
            model: Some(&model),
            provider: Some(&provider),
        },
        same,
    );
    assert_eq!(fields.output_price, Some(dec!(9)));
    assert_eq!(fields.input_price, Some(dec!(2.250)), "90 % of 2.50");
    assert_eq!(origin.share, Some(dec!(0.9)));
    assert_eq!(origin.version, Some(model.id));

    let only_prices = PriceVersion {
        percent: None,
        ..model.clone()
    };
    let (fields, origin) = apply(
        listed(),
        InForce {
            model: Some(&only_prices),
            provider: Some(&provider),
        },
        same,
    );
    assert_eq!(fields.output_price, Some(dec!(9)));
    assert_eq!(fields.input_price, Some(dec!(1.250)), "the provider's 50 %");
    assert_eq!(origin.version, Some(only_prices.id));
    assert_eq!(origin.share, Some(dec!(0.5)));
}

#[test]
fn a_percentage_of_nothing_prices_nothing_and_zero_percent_is_free() {
    let v = PriceVersion {
        percent: Some(dec!(80)),
        ..version(T0)
    };
    let (fields, _) = apply(
        Fields::default(),
        InForce {
            model: None,
            provider: Some(&v),
        },
        same,
    );
    assert_eq!(fields.input_price, None);
    let free = PriceVersion {
        percent: Some(dec!(0)),
        ..version(T0)
    };
    let (fields, _) = apply(
        listed(),
        InForce {
            model: Some(&free),
            provider: None,
        },
        same,
    );
    assert_eq!(fields.input_price, Some(dec!(0)));
    assert_eq!(fields.output_price, Some(dec!(0)));
}

#[test]
fn a_schedule_holds_each_version_from_its_start_and_a_removal_returns_to_the_catalogue() {
    let first = PriceVersion {
        percent: Some(dec!(80)),
        ..version(T0)
    };
    let removed = PriceVersion {
        removed: true,
        ..version(T1)
    };
    let schedule = PriceSchedule {
        model: vec![first.clone(), removed],
        provider: Vec::new(),
    };
    assert_eq!(schedule.at(T0 - time::Duration::SECOND).model, None);
    assert_eq!(schedule.at(T0).model, Some(&first));
    assert_eq!(
        schedule.at(T1 - time::Duration::MILLISECOND).model,
        Some(&first)
    );
    assert_eq!(schedule.at(T1).model, None);
}

#[test]
fn prices_in_another_currency_are_converted_and_only_the_projects_own() {
    let v = PriceVersion {
        prices: Some(Fields {
            input_price: Some(dec!(2)),
            currency: Some("EUR".into()),
            ..Fields::default()
        }),
        ..version(T0)
    };
    let mut asked = 0;
    let (fields, _) = apply(
        listed(),
        InForce {
            model: Some(&v),
            provider: None,
        },
        |mut p| {
            asked += 1;
            assert_eq!(p.currency.take().as_deref(), Some("EUR"));
            p.input_price = p.input_price.map(|x| x * dec!(1.1));
            p
        },
    );
    assert_eq!(asked, 1);
    assert_eq!(fields.input_price, Some(dec!(2.2)));
    assert_eq!(fields.currency, None);
}

// The prices a project set as model overrides moved out of them: the model's other overrides
// over KPMR, then its prices over that, must cost exactly what the overrides did.
#[test]
fn prices_split_from_the_overrides_cost_what_the_overrides_did() {
    let kpmr = listed();
    let cases = [
        Fields {
            input_price: Some(dec!(1)),
            display_name: Some("Mine".into()),
            ..Fields::default()
        },
        Fields {
            output_price: Some(dec!(4)),
            reasoning_price: Some(dec!(6)),
            context_limit: Some(1000),
            ..Fields::default()
        },
        Fields {
            cache_write_1h_price: Some(dec!(7)),
            ..Fields::default()
        },
        Fields {
            input_price: Some(dec!(3)),
            price_tiers: Some(vec![PriceTier {
                context_above: 100_000,
                input_price: Some(dec!(6)),
                output_price: None,
                cache_read_price: None,
                cache_write_price: None,
                cache_write_1h_price: None,
            }]),
            input_audio_price: Some(dec!(1)),
            ..Fields::default()
        },
        Fields {
            unit_prices: Some(vec![UnitPrice {
                per: "image".into(),
                of: "output".into(),
                usd: dec!(0.04),
                ..UnitPrice::default()
            }]),
            timeout_seconds: Some(30),
            ..Fields::default()
        },
        Fields {
            egress_dialect: None,
            efforts: Some(vec!["low".into()]),
            ..Fields::default()
        },
    ];
    for overrides in cases {
        let before = overrides.clone().over_kpmr(kpmr.clone());
        let rest = overrides.clone().without_prices().over_kpmr(kpmr.clone());
        let own = overrides.prices_only();
        let v = PriceVersion {
            prices: Some(own.clone()),
            ..version(T0)
        };
        let after = if own.sets_a_price() {
            apply(
                rest,
                InForce {
                    model: Some(&v),
                    provider: None,
                },
                same,
            )
            .0
        } else {
            rest
        };
        assert_eq!(after, before, "{overrides:?}");
    }
}

#[test]
fn a_project_price_takes_only_prices_and_a_percentage_in_range() {
    let refused = |prices: Option<Fields>, percent: Option<Decimal>| {
        validate(prices.as_ref(), percent).unwrap_err().field
    };
    assert_eq!(
        refused(
            Some(Fields {
                context_limit: Some(5),
                input_price: Some(dec!(1)),
                ..Fields::default()
            }),
            None
        ),
        "context_limit"
    );
    assert_eq!(refused(None, Some(dec!(1000.5))), "percent");
    assert_eq!(refused(None, Some(dec!(-1))), "percent");
    assert_eq!(refused(None, Some(dec!(12.34567))), "percent");
    assert_eq!(refused(None, None), "prices");
    assert_eq!(
        refused(
            Some(Fields {
                currency: Some("EUR".into()),
                ..Fields::default()
            }),
            None
        ),
        "prices"
    );
    assert_eq!(
        refused(
            Some(Fields {
                input_price: Some(dec!(-1)),
                ..Fields::default()
            }),
            None
        ),
        "input_price"
    );
    assert_eq!(
        refused(
            Some(Fields {
                input_price: Some(dec!(1)),
                currency: Some("euro".into()),
                ..Fields::default()
            }),
            None
        ),
        "currency"
    );
    assert!(validate(None, Some(dec!(0))).is_ok());
    assert!(validate(None, Some(dec!(1000))).is_ok());
    assert!(
        validate(
            Some(&Fields {
                input_price: Some(dec!(0)),
                ..Fields::default()
            }),
            None
        )
        .is_ok()
    );
}

#[test]
fn a_batch_share_scales_as_before() {
    let half = crate::cost::at_share(&listed(), 50);
    let mut scaled = listed().scaled(dec!(0.5));
    scaled.unit_prices = listed().unit_prices;
    assert_eq!(half, scaled, "all but the price of a web search");
    assert_eq!(half.input_price, Some(dec!(1.250)));
}

#[test]
fn a_batch_pays_the_full_price_for_a_web_search() {
    let mut prices = listed();
    prices.unit_prices = Some(vec![search(dec!(0.01))]);
    let half = crate::cost::at_share(&prices, 50);
    assert_eq!(half.input_price, Some(dec!(1.250)));
    assert_eq!(crate::cost::search_price(&half), Some(dec!(0.01)));
    assert_eq!(
        crate::cost::search_price(&prices.scaled(dec!(0.5))),
        Some(dec!(0.005)),
        "a project that pays half of KPMR's price pays half for a search too"
    );
}

fn search(usd: rust_decimal::Decimal) -> crate::catalogue::UnitPrice {
    serde_json::from_value(serde_json::json!({ "per": "search", "of": "input", "usd": usd }))
        .unwrap()
}

#[test]
fn a_projects_own_token_price_leaves_the_price_of_a_web_search() {
    let mut kpmr = listed();
    let image = serde_json::from_value(
        serde_json::json!({ "per": "image", "of": "output", "usd": "0.04" }),
    )
    .unwrap();
    kpmr.unit_prices = Some(vec![image, search(dec!(0.01))]);
    let own = |prices: Fields| prices.over_kpmr(kpmr.clone()).unit_prices;
    let input = Fields {
        input_price: Some(dec!(1)),
        ..Fields::default()
    };
    assert_eq!(own(input.clone()), Some(vec![search(dec!(0.01))]));
    assert_eq!(
        own(Fields {
            unit_prices: Some(vec![search(dec!(0.002))]),
            ..input.clone()
        }),
        Some(vec![search(dec!(0.002))])
    );
    kpmr.unit_prices = None;
    assert_eq!(input.over_kpmr(kpmr).unit_prices, None);
}

#[test]
fn a_projects_own_price_per_web_search_leaves_the_other_unit_prices() {
    let image = |usd: &str| -> crate::catalogue::UnitPrice {
        serde_json::from_value(serde_json::json!({ "per": "image", "of": "output", "usd": usd }))
            .unwrap()
    };
    let mut kpmr = listed();
    kpmr.unit_prices = Some(vec![image("0.04"), search(dec!(0.01))]);
    let own = |units: Vec<_>, input_price| {
        let prices = Fields {
            input_price,
            unit_prices: Some(units),
            ..Fields::default()
        };
        prices.over_kpmr(kpmr.clone()).unit_prices
    };
    assert_eq!(
        own(vec![search(dec!(0.002))], None),
        Some(vec![search(dec!(0.002)), image("0.04")])
    );
    assert_eq!(
        own(vec![image("0.03")], None),
        Some(vec![image("0.03"), search(dec!(0.01))])
    );
    assert_eq!(
        own(vec![search(dec!(0.002))], Some(dec!(1))),
        Some(vec![search(dec!(0.002))]),
        "a token price of the project's own is the price of what KPMR lists per unit"
    );
    assert_eq!(own(vec![], None), Some(vec![]), "none at all");
}
