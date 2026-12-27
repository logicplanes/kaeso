#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use super::*;

fn rules(detectors: &[(Detector, RuleAction)]) -> Rules {
    Rules {
        detectors: detectors.iter().copied().collect(),
        ..Rules::default()
    }
}

fn masked(detector: Detector, text: &str) -> Option<String> {
    let scanner = rules(&[(detector, RuleAction::Mask)]).compile().unwrap();
    scanner.masker().text(text)
}

fn finds(detector: Detector, yes: &[&str], no: &[&str]) {
    for t in yes {
        assert!(masked(detector, t).is_some(), "{detector:?} finds {t}");
    }
    for t in no {
        assert_eq!(masked(detector, t), None, "{detector:?} leaves {t}");
    }
}

#[test]
fn secrets_are_the_key_shapes_kaeso_knows() {
    finds(
        Detector::Secrets,
        &[
            "key sk-ant-api03-abcdefghijklmnopqrstuvwxyz",
            "sk-kso-0123456789abcdef0123456789abcdef",
            "gsk_0123456789abcdefABCDEF",
            "AKIAIOSFODNN7EXAMPLE",
            "ghp_0123456789abcdefghijklmnopqrstuvwxyzAB",
            "github_pat_11ABCDEFG0123456789_abcdefghijklmnop",
            "glpat-0123456789abcdefghij",
            "-----BEGIN RSA PRIVATE KEY-----\nMIIEow\n-----END RSA PRIVATE KEY-----",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NSJ9.c2lnbmF0dXJlLXNpZ25lZA",
        ],
        &[
            "sk-short",
            "the task-force met",
            "AKIA0123",
            "-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----",
        ],
    );
    assert_eq!(
        masked(
            Detector::Secrets,
            "use sk-ant-api03-abcdefghijklmnopqrstuvwxyz now"
        )
        .unwrap(),
        "use [API_KEY_1] now"
    );
    assert_eq!(
        masked(
            Detector::Secrets,
            "-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----"
        )
        .unwrap(),
        "[PRIVATE_KEY_1]"
    );
}

#[test]
fn personal_data_has_a_checkable_form() {
    finds(
        Detector::Email,
        &["mail ada@example.com", "a.b+c@mail.example.co.uk"],
        &["ada@", "@example.com", "ada at example dot com"],
    );
    finds(
        Detector::Phone,
        &["call +4930123456", "(+14155550123)"],
        &["call 030 123456", "+0123456789", "+123", "x+4930123456"],
    );
    finds(
        Detector::Iban,
        &["DE89370400440532013000", "IBAN GB82 WEST 1234 5698 7654 32"],
        &["DE89370400440532013001", "GB82 WEST 1234 5698 7654 33"],
    );
    finds(
        Detector::Card,
        &[
            "4111111111111111",
            "card 4111 1111 1111 1111",
            "5500-0000-0000-0004",
        ],
        &["4111111111111112", "1234 5678 9012", "order 2026111612"],
    );
    finds(
        Detector::Ip,
        &["from 192.0.2.7", "2001:db8::1", "fe80::1ff:fe23:4567:890a"],
        &["999.1.1.1", "version 1.2.3", "a:b", "12:30"],
    );
}

#[test]
fn the_same_value_keeps_its_placeholder_within_a_request() {
    let scanner = rules(&[(Detector::Email, RuleAction::Mask)])
        .compile()
        .unwrap();
    let mut m = scanner.masker();
    assert_eq!(
        m.text("ada@example.com and bob@example.com").unwrap(),
        "[EMAIL_1] and [EMAIL_2]"
    );
    assert_eq!(m.text("again ada@example.com").unwrap(), "again [EMAIL_1]");
    assert_eq!(m.found["email"].count, 3);
    assert_eq!(m.found["email"].detector, "email");
    assert_eq!(
        m.logged(),
        [
            ("ada@example.com".to_owned(), "[EMAIL_1]".to_owned()),
            ("bob@example.com".to_owned(), "[EMAIL_2]".to_owned())
        ]
    );
    assert_eq!(
        m.restorer(),
        None,
        "nothing is restored unless the rules ask"
    );
}

#[test]
fn block_and_flag_change_nothing_and_say_what_they_found() {
    let scanner = rules(&[
        (Detector::Card, RuleAction::Block),
        (Detector::Email, RuleAction::Flag),
    ])
    .compile()
    .unwrap();
    let mut m = scanner.masker();
    assert_eq!(m.text("pay 4111111111111111 for ada@example.com"), None);
    assert_eq!(m.blocked.as_deref(), Some("card"));
    assert_eq!(m.found["email"].action, Some(RuleAction::Flag));
    assert!(m.logged().is_empty());

    let blocked_logged = Rules {
        mask_log: true,
        ..rules(&[(Detector::Card, RuleAction::Block)])
    }
    .compile()
    .unwrap();
    let mut m = blocked_logged.masker();
    assert_eq!(m.text("pay 4111111111111111"), None);
    assert_eq!(
        m.logged(),
        [("4111111111111111".to_owned(), "[CARD_1]".to_owned())]
    );

    let logged = Rules {
        mask_log: true,
        ..rules(&[(Detector::Email, RuleAction::Flag)])
    }
    .compile()
    .unwrap();
    let mut m = logged.masker();
    assert_eq!(
        m.text("ada@example.com"),
        None,
        "the request goes out unchanged"
    );
    assert_eq!(
        m.logged(),
        [("ada@example.com".to_owned(), "[EMAIL_1]".to_owned())]
    );
}

#[test]
fn a_card_or_iban_next_to_other_groups_is_still_found() {
    let scanner = rules(&[
        (Detector::Card, RuleAction::Mask),
        (Detector::Iban, RuleAction::Mask),
    ])
    .compile()
    .unwrap();
    for (text, masked) in [
        ("4111 1111 1111 1111 123", "[CARD_1] 123"),
        ("4111111111111111 123", "[CARD_1] 123"),
        ("4111-1111-1111-1111 12/29 123", "[CARD_1] 12/29 123"),
        ("id 7 4111 1111 1111 1111", "id 7 [CARD_1]"),
        ("ES91 2100 0418 4502 0005 1332 PAID", "[IBAN_1] PAID"),
        ("ES91 2100 0418 4502 0005 1332 PAID OK", "[IBAN_1] PAID OK"),
        (
            "ES91 2100 0418 4502 0005 1332 PAID 2026",
            "[IBAN_1] PAID 2026",
        ),
        ("ref 501 4111 1111 1111 1111", "ref 501 [CARD_1]"),
    ] {
        assert_eq!(scanner.masker().text(text).as_deref(), Some(masked));
    }
    assert_eq!(masked(Detector::Card, "1234 5678 9012 3456 789"), None);
    assert_eq!(
        masked(Detector::Card, "3 1 4 1 5 9 2 6 5 3 5 8 9 7 9 3 2 3 8"),
        None
    );
    assert_eq!(
        masked(Detector::Iban, "ES91 2100 0418 4502 0005 1332 2026"),
        None
    );
    assert_eq!(
        masked(Detector::Iban, "DE89 3704 0044 0532 0130 01 OK"),
        None
    );
}

#[test]
fn overlapping_finds_keep_the_earliest_and_longest() {
    let scanner = rules(&[
        (Detector::Email, RuleAction::Mask),
        (Detector::Ip, RuleAction::Mask),
    ])
    .compile()
    .unwrap();
    assert_eq!(
        scanner.masker().text("root@192.0.2.7.example.com").unwrap(),
        "[EMAIL_1]"
    );
}

#[test]
fn a_stricter_rule_still_acts_on_a_value_inside_a_longer_find() {
    let text = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz@example.com";
    let scan = |detectors: &[(Detector, RuleAction)], mask_log: bool, text: &str| {
        let scanner = Rules {
            mask_log,
            ..rules(detectors)
        }
        .compile()
        .unwrap();
        let mut m = scanner.masker();
        let out = m.text(text);
        (out, m.blocked.clone(), m.logged().to_vec())
    };
    let pair = |v: &str, p: &str| (v.to_owned(), p.to_owned());

    let (_, blocked, _) = scan(
        &[
            (Detector::Secrets, RuleAction::Block),
            (Detector::Email, RuleAction::Flag),
        ],
        false,
        text,
    );
    assert_eq!(blocked.as_deref(), Some("api_key"));

    let (out, blocked, logged) = scan(
        &[
            (Detector::Secrets, RuleAction::Block),
            (Detector::Email, RuleAction::Mask),
        ],
        false,
        text,
    );
    assert_eq!(blocked.as_deref(), Some("api_key"));
    assert_eq!(out.as_deref(), Some("[EMAIL_1]"));
    assert_eq!(logged, [pair(text, "[EMAIL_1]")]);

    let (out, blocked, logged) = scan(
        &[
            (Detector::Secrets, RuleAction::Mask),
            (Detector::Email, RuleAction::Flag),
        ],
        true,
        text,
    );
    assert_eq!(blocked, None);
    assert_eq!(out.as_deref(), Some("[API_KEY_1]@example.com"));
    assert_eq!(
        logged,
        [
            pair(text, "[EMAIL_1]"),
            pair("sk-ant-api03-abcdefghijklmnopqrstuvwxyz", "[API_KEY_1]")
        ]
    );
    assert_eq!(log_text(&logged, text), "[EMAIL_1]");

    let (out, blocked, _) = scan(
        &[
            (Detector::Email, RuleAction::Mask),
            (Detector::Ip, RuleAction::Flag),
        ],
        false,
        "root@192.0.2.7.example.com",
    );
    assert_eq!(blocked, None);
    assert_eq!(out.as_deref(), Some("[EMAIL_1]"));
}

#[test]
fn custom_patterns_are_checked_and_named() {
    let custom = |name: &str, pattern: &str| Rules {
        custom: vec![CustomRule {
            name: name.to_owned(),
            pattern: pattern.to_owned(),
            action: RuleAction::Mask,
        }],
        ..Rules::default()
    };
    let scanner = custom("order_id", r"ORD-\d{6}").compile().unwrap();
    let mut m = scanner.masker();
    assert_eq!(m.text("see ORD-123456").unwrap(), "see [ORDER_ID_1]");
    assert_eq!(m.found["order_id"].detector, "custom");
    assert_eq!(
        custom("Order", "x").compile().unwrap_err(),
        RulesError::Name(0)
    );
    assert_eq!(
        custom("email", "x").compile().unwrap_err(),
        RulesError::Name(0)
    );
    assert_eq!(
        custom("a", "").compile().unwrap_err(),
        RulesError::Length(0)
    );
    assert_eq!(
        custom("a", &"a".repeat(MAX_PATTERN + 1))
            .compile()
            .unwrap_err(),
        RulesError::Length(0)
    );
    assert_eq!(
        custom("a", "(").compile().unwrap_err(),
        RulesError::Pattern(0)
    );
    assert_eq!(
        custom("a", r"\w{1000}{1000}").compile().unwrap_err(),
        RulesError::Pattern(0),
        "a pattern whose program grows past the limit is refused"
    );
    let mut twice = custom("a", "x");
    twice.custom.push(twice.custom[0].clone());
    assert_eq!(twice.compile().unwrap_err(), RulesError::Repeated(1));
    let mut many = custom("a", "x");
    many.custom = (0..=MAX_CUSTOM)
        .map(|i| CustomRule {
            name: format!("p{i}"),
            pattern: "x".to_owned(),
            action: RuleAction::Flag,
        })
        .collect();
    assert_eq!(many.compile().unwrap_err(), RulesError::TooMany);
    assert_eq!(Rules::default().compile().unwrap_err(), RulesError::Empty);
}

#[test]
fn restoring_puts_values_back_also_across_pieces() {
    let scanner = Rules {
        restore: true,
        ..rules(&[(Detector::Email, RuleAction::Mask)])
    }
    .compile()
    .unwrap();
    let mut m = scanner.masker();
    m.text("ada@example.com").unwrap();
    let r = m.restorer().unwrap();
    assert_eq!(r.restore("Hi [EMAIL_1]!"), "Hi ada@example.com!");
    assert_eq!(r.longest(), "[EMAIL_1]".len());
    let mut s = r.stream();
    let mut out = String::new();
    for piece in ["Write to [EM", "AIL_", "1] or [", "x] today"] {
        out.push_str(&s.push(piece));
    }
    out.push_str(&s.finish());
    assert_eq!(out, "Write to ada@example.com or [x] today");
    let mut s = r.stream();
    assert_eq!(s.push("a [EMA"), "a ");
    assert_eq!(s.finish(), "a [EMA".get(2..).unwrap());
}

#[test]
fn logged_text_is_masked_also_where_json_escapes_the_value() {
    let pairs = vec![
        ("ada@example.com".to_owned(), "[EMAIL_1]".to_owned()),
        ("line\none".to_owned(), "[SECRET_1]".to_owned()),
    ];
    assert_eq!(
        log_text(&pairs, r#"{"a":"ada@example.com","b":"line\none"}"#),
        r#"{"a":"[EMAIL_1]","b":"[SECRET_1]"}"#
    );
}

#[test]
fn checks_hold_for_their_edge_cases() {
    assert!(!luhn("12"));
    assert!(!iban("DE89!70400440532013000"));
    assert!(!iban("DE89"));
    assert!(passes(Check::Ipv6, "::1"));
    assert!(!passes(Check::Ipv6, "1:2"));
    assert_eq!(
        Detector::ALL.map(Detector::as_str),
        ["secrets", "email", "phone", "iban", "card", "ip"]
    );
    assert_eq!(
        [RuleAction::Mask, RuleAction::Block, RuleAction::Flag].map(RuleAction::as_str),
        ["mask", "block", "flag"]
    );
}

#[test]
fn a_value_written_as_a_json_number_is_masked_as_a_string() {
    let scanner = rules(&[(Detector::Card, RuleAction::Mask)])
        .compile()
        .unwrap();
    let mut m = scanner.masker();
    let masked = m
        .json(r#"{"note":"card \"4111111111111111\"","card":4111111111111111}"#)
        .unwrap();
    assert_eq!(masked, r#"{"note":"card \"[CARD_1]\"","card":"[CARD_1]"}"#);
    assert!(serde_json::from_str::<serde_json::Value>(&masked).is_ok());
}

#[test]
fn json_strings_with_escapes_are_masked_as_what_they_say() {
    let scanner = rules(&[(Detector::Email, RuleAction::Mask)])
        .compile()
        .unwrap();
    let mut m = scanner.masker();
    let masked = m
        .json(r#"{"a":"Reach me:\nada@example.com \ud83d","b":"ada\u0040example.com","c":"ada@example.com","d":"x\ty"}"#)
        .unwrap();
    assert_eq!(
        masked,
        "{\"a\":\"Reach me:\\n[EMAIL_1] \u{fffd}\",\"b\":\"[EMAIL_1]\",\"c\":\"[EMAIL_1]\",\"d\":\"x\\ty\"}"
    );
    assert!(serde_json::from_str::<serde_json::Value>(&masked).is_ok());
    assert_eq!(m.logged().len(), 1, "one value, however it is written");
    assert_eq!(
        m.found.values().map(|f| f.count).sum::<u32>(),
        3,
        "each place counts once"
    );
    assert_eq!(m.json(r#"{"d":"x\ty"}"#), None);
}

#[test]
fn a_value_masked_as_a_json_number_goes_back_into_json_as_a_number() {
    let restoring = |text: &str, other: &str| {
        let mut r = rules(&[(Detector::Card, RuleAction::Mask)]);
        r.restore = true;
        let scanner = r.compile().unwrap();
        let mut m = scanner.masker();
        m.json(text).unwrap();
        m.text(other);
        m.restorer().unwrap()
    };
    let r = restoring(r#"{"card":4111111111111111}"#, "nothing");
    assert_eq!(
        r.restore_json(r#"{"card":"[CARD_1]","note":"card [CARD_1]"}"#),
        r#"{"card":4111111111111111,"note":"card 4111111111111111"}"#
    );
    assert_eq!(r.restore("card [CARD_1]"), "card 4111111111111111");
    let texted = restoring(
        r#"{"card":4111111111111111}"#,
        "and as text 4111111111111111",
    );
    assert_eq!(
        texted.restore_json(r#"{"card":"[CARD_1]"}"#),
        r#"{"card":4111111111111111}"#,
        "plain text elsewhere doesn't make the number a string"
    );
    let both = restoring(
        r#"{"card":4111111111111111,"copy":"4111111111111111"}"#,
        "nothing",
    );
    assert_eq!(
        both.restore_json(r#"{"card":"[CARD_1]"}"#),
        r#"{"card":"4111111111111111"}"#,
        "a value the request also had as a whole JSON string stays a string"
    );
    let mut merged = Restorer::default();
    merged.extend(&r);
    assert_eq!(
        merged.restore_json(r#"{"card":"[CARD_1]"}"#),
        r#"{"card":4111111111111111}"#
    );
}

#[test]
fn logged_json_keeps_a_value_outside_a_string_as_a_string_placeholder() {
    let pairs = vec![("4111111111111111".to_owned(), "[CARD_1]".to_owned())];
    assert_eq!(
        log_json(
            &pairs,
            r#"{"card":4111111111111111,"note":"4111111111111111","list":[4111111111111111]}"#
        ),
        r#"{"card":"[CARD_1]","note":"[CARD_1]","list":["[CARD_1]"]}"#
    );
    assert_eq!(log_json(&pairs, r#"{"a":1}"#), r#"{"a":1}"#);
}

#[test]
fn a_match_inside_a_json_number_or_literal_quotes_the_whole_token() {
    let mut r = Rules {
        custom: vec![CustomRule {
            name: "price".to_owned(),
            pattern: r"\b42\b".to_owned(),
            action: RuleAction::Mask,
        }],
        ..Rules::default()
    };
    r.restore = true;
    let scanner = r.compile().unwrap();
    let mut m = scanner.masker();
    let masked = m
        .json(r#"{"price":42.50,"list":[1,42,-42.5,420],"note":"42 USD","currency":"USD"}"#)
        .unwrap();
    assert_eq!(
        masked,
        r#"{"price":"[PRICE_1].50","list":[1,"[PRICE_1]","-[PRICE_1].5",420],"note":"[PRICE_1] USD","currency":"USD"}"#
    );
    let parsed: serde_json::Value = serde_json::from_str(&masked).unwrap();
    assert_eq!(parsed["currency"], "USD");
    let pairs = vec![("42".to_owned(), "[PRICE_1]".to_owned())];
    assert_eq!(
        log_json(&pairs, r#"{"price":42.50,"currency":"USD"}"#),
        r#"{"price":"[PRICE_1].50","currency":"USD"}"#
    );
}

#[test]
fn whole_and_partial_numbers_go_back_as_the_numbers_they_were() {
    let mut r = Rules {
        custom: vec![CustomRule {
            name: "price".to_owned(),
            pattern: r"\b42\b".to_owned(),
            action: RuleAction::Mask,
        }],
        ..Rules::default()
    };
    r.restore = true;
    let scanner = r.compile().unwrap();
    let mut m = scanner.masker();
    let sent = m.json(r#"{"quantity":42,"price":42.50}"#).unwrap();
    assert_eq!(sent, r#"{"quantity":"[PRICE_1]","price":"[PRICE_1].50"}"#);
    let restorer = m.restorer().unwrap();
    assert_eq!(
        restorer.restore_json(&sent),
        r#"{"quantity":42,"price":42.50}"#
    );
    assert_eq!(
        restorer.restore_json(r#"{"note":"[PRICE_1] items at [PRICE_1].50"}"#),
        r#"{"note":"42 items at 42.50"}"#
    );
    assert_eq!(
        restorer.restore_json(
            r#"{"by_price":{"[PRICE_1].50" : "[PRICE_1].50","x":"say \"[PRICE_1]\""}}"#
        ),
        r#"{"by_price":{"42.50" : 42.50,"x":"say \"42\""}}"#,
        "keys and quotes inside strings stay strings"
    );
}

#[test]
fn of_two_scans_with_one_placeholder_the_first_restores() {
    let price = |n: &str| {
        let mut r = Rules {
            custom: vec![CustomRule {
                name: "price".to_owned(),
                pattern: format!(r"\b{n}\b"),
                action: RuleAction::Mask,
            }],
            ..Rules::default()
        };
        r.restore = true;
        let scanner = r.compile().unwrap();
        let mut m = scanner.masker();
        m.json(&format!(r#"{{"price":{n}}}"#)).unwrap();
        m.restorer().unwrap()
    };
    let mut merged = Restorer::default();
    merged.extend(&price("99"));
    merged.extend(&price("42"));
    assert_eq!(
        merged.restore_json(r#"{"price":"[PRICE_1]"}"#),
        r#"{"price":99}"#
    );
    assert_eq!(merged.restore("[PRICE_1]"), "99");
}

fn addresses(n: usize) -> String {
    (0..n).fold(String::new(), |text, i| {
        text + &format!("10.{}.{}.{} ", i >> 16, (i >> 8) & 255, i & 255)
    })
}

#[test]
fn tens_of_thousands_of_values_are_masked_restored_and_logged() {
    let scanner = Rules {
        restore: true,
        ..rules(&[(Detector::Ip, RuleAction::Mask)])
    }
    .compile()
    .unwrap();
    let text = addresses(50_000);
    let mut m = scanner.masker();
    let masked = m.text(&text).unwrap();
    assert!(masked.starts_with("[IP_1] [IP_2] "), "{masked:.40}");
    assert!(masked.ends_with(" [IP_50000] "));
    let mut restorer = Restorer::default();
    restorer.extend(&m.restorer().unwrap());
    restorer.extend(&m.restorer().unwrap());
    assert_eq!(restorer.restore(&masked), text);
    let mut stream = restorer.stream();
    let mut out: String = masked
        .as_bytes()
        .chunks(7)
        .map(|piece| stream.push(std::str::from_utf8(piece).unwrap()))
        .collect();
    out.push_str(&stream.finish());
    assert_eq!(out, text);
    assert_eq!(log_text(m.logged(), &text), masked);
}

#[test]
fn a_request_with_more_values_than_the_rules_keep_says_so() {
    let ip = |action| rules(&[(Detector::Ip, action)]).compile().unwrap();
    let masks = ip(RuleAction::Mask);
    let mut m = masks.masker();
    m.text(&addresses(MAX_VALUES)).unwrap();
    m.text("again 10.0.0.7").unwrap();
    assert!(!m.too_many, "a value seen before is no other one");
    m.text("and 192.0.2.1");
    assert!(m.too_many);
    assert_eq!(m.logged().len(), MAX_VALUES);

    let counts = ip(RuleAction::Flag);
    let mut m = counts.masker();
    m.text(&addresses(MAX_VALUES + 1));
    assert!(!m.too_many, "values that are only counted aren't kept");
    assert_eq!(m.found["ip"].count as usize, MAX_VALUES + 1);
}

fn log_text(pairs: &[(String, String)], text: &str) -> String {
    LogMask::new(pairs).one(text, false)
}

fn log_json(pairs: &[(String, String)], text: &str) -> String {
    LogMask::new(pairs).one(text, true)
}

fn pairs(values: &[(&str, &str)]) -> Vec<(String, String)> {
    values
        .iter()
        .map(|(v, p)| ((*v).to_owned(), (*p).to_owned()))
        .collect()
}

// Enough values that nothing holds for an automaton to look for them all.
fn many(mut values: Vec<(String, String)>) -> Vec<(String, String)> {
    values.extend((0..=FEW).map(|i| (format!("~{i:04}"), format!("[NONE_{i}]"))));
    values
}

#[test]
fn the_log_keeps_no_part_of_a_value() {
    let long = "x".repeat(SET_BYTES + 1);
    let few = pairs(&[
        ("4111", "[A_1]"),
        ("4111 1111 1111 1111", "[CARD_1]"),
        ("order id 4111", "[ORDER_1]"),
        ("abab", "[B_1]"),
        (&long, "[TOKEN_1]"),
        ("1", "[QTY_1]"),
        ("", "[EMPTY_1]"),
    ]);
    for values in [few.clone(), many(few)] {
        for (text, masked) in [
            ("4111 1111 1111 1111 and 4111", "[CARD_1] and [A_1]"),
            ("order id 4111 1111 1111 1111", "[ORDER_1][CARD_1]"),
            ("ababab", "[B_1][B_1]"),
            // What was put in isn't searched again.
            ("1 for order id 4111", "[QTY_1] for [ORDER_1]"),
        ] {
            assert_eq!(log_text(&values, text), masked);
        }
        assert_eq!(
            log_text(&values, &format!("4111 {long}")),
            "[A_1] [TOKEN_1]"
        );
    }
}

#[test]
fn logged_json_is_masked_however_it_writes_a_value() {
    let few = pairs(&[("M\u{fc}ller\n\u{1f600}", "[NAME_1]"), ("42", "[PRICE_1]")]);
    for values in [few.clone(), many(few)] {
        for name in ["M\u{fc}ller\\n\u{1f600}", "M\\u00fcller\\n\\ud83d\\ude00"] {
            assert_eq!(
                log_json(&values, &format!(r#"{{"to":"{name}","cost":42.50}}"#)),
                r#"{"to":"[NAME_1]","cost":"[PRICE_1].50"}"#
            );
        }
    }
}

#[test]
fn a_text_made_of_values_nested_in_each_other_is_given_up() {
    let nested: Vec<(String, String)> = (1..200)
        .map(|n| ("a".repeat(n), format!("[A_{n}]")))
        .collect();
    let mut text = "a".repeat(10_000);
    assert!(!LogMask::new(&nested).apply(&mut text, |t, mask| {
        if let Some(masked) = mask(t, false) {
            *t = masked;
        }
    }));
    assert_eq!(log_text(&nested, "b aaa b"), "b [A_3] b");
}

proptest::proptest! {
    #[test]
    fn many_values_are_masked_as_a_few_are(
        values in proptest::collection::vec("[ab1\"\\\\é]{1,4}", 1..8),
        text in "[ab1 \"\\\\é{}:,]{0,40}",
        json in proptest::bool::ANY,
    ) {
        let few: Vec<(String, String)> = values
            .into_iter()
            .enumerate()
            .map(|(i, v)| (v, format!("[V_{i}]")))
            .collect();
        proptest::prop_assert_eq!(
            LogMask::new(&few).one(&text, json),
            LogMask::new(&many(few.clone())).one(&text, json)
        );
    }
}

// Without `perf` the regex crate runs every pattern on its slowest engine: the built-in rules
// scan ran about 30 times slower in a measurement (2 MiB/s instead of 63). The gateway's other
// dependencies happen to enable regex's defaults today; this crate names its engines itself so
// that a change there can't take them away.
#[test]
fn the_rules_regexes_are_built_with_their_fast_engines() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::process::Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--no-deps"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let regex = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == env!("CARGO_PKG_NAME"))
        .and_then(|p| p["dependencies"].as_array())
        .and_then(|deps| deps.iter().find(|d| d["name"] == "regex"))
        .expect("kaeso-core depends on regex");
    let features: Vec<&str> = regex["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let defaults = regex["uses_default_features"] == true;
    for feature in ["std", "perf", "unicode"] {
        assert!(
            defaults || features.contains(&feature),
            "regex is built without `{feature}`: {features:?}"
        );
    }
}
