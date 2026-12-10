use kaeso_kpp::{
    Answer as KppAnswer, ChoiceAnswer, DecideResponse, GenerateRequest, Message, Refusal,
    ToolResultBlock,
};
use serde_json::json;

use super::*;
use crate::catalogue::route::Step;
use crate::id::CatalogueModelId;

fn step(extra: serde_json::Value) -> ClassifyStep {
    let mut value = json!({
        "type": "classify",
        "model": CatalogueModelId::from_uuid(Uuid::from_u128(100)).to_string(),
        "question": "How hard is it?",
        "branches": [
            { "label": "simple", "description": "Short answers.", "step": { "type": "model", "model": CatalogueModelId::from_uuid(Uuid::from_u128(1)).to_string() } },
            { "label": "complex", "description": "Code and proofs.", "step": { "type": "model", "model": CatalogueModelId::from_uuid(Uuid::from_u128(2)).to_string() } }
        ],
        "else": { "type": "model", "model": CatalogueModelId::from_uuid(Uuid::from_u128(2)).to_string() }
    });
    if let (Some(v), Some(e)) = (value.as_object_mut(), extra.as_object()) {
        v.extend(e.clone());
    }
    match serde_json::from_value(value).unwrap() {
        Step::Classify(c) => c,
        other => panic!("{other:?}"),
    }
}

fn user(blocks: Vec<Block>) -> Message {
    Message::new(Role::User, blocks)
}

fn chat(messages: Vec<Message>) -> Request {
    let mut g = GenerateRequest::new("fast");
    g.messages = messages;
    Request::Generate(g)
}

fn tool_result() -> Block {
    Block::ToolResult(ToolResultBlock::new(
        "call_1",
        vec![Block::text("file contents")],
    ))
}

#[test]
fn the_last_message_a_person_wrote_is_read_through_a_tool_loop() {
    let req = chat(vec![
        user(vec![
            Block::text("<system-reminder>\nToday's date is 2026-12-10.\n</system-reminder>\n"),
            Block::text("Refactor the parser into two modules."),
        ]),
        Message::assistant("Reading it."),
        user(vec![
            tool_result(),
            Block::text("<system-reminder>The todo list changed.</system-reminder>"),
        ]),
        Message::assistant("Done with step one."),
        user(vec![tool_result()]),
    ]);
    assert_eq!(
        excerpt(&req, &step(json!({}))).as_deref(),
        Some("Refactor the parser into two modules.")
    );
}

#[test]
fn reads_picks_the_first_the_last_or_every_message() {
    let req = chat(vec![
        user(vec![Block::text(
            "<environment_context>\n  <cwd>/home/user/project</cwd>\n</environment_context>",
        )]),
        user(vec![Block::text("Remember 4817. Reply ok.")]),
        Message::assistant("ok"),
        user(vec![Block::text("What number?")]),
    ]);
    assert_eq!(
        excerpt(&req, &step(json!({}))).as_deref(),
        Some("What number?")
    );
    assert_eq!(
        excerpt(&req, &step(json!({ "reads": "first_message" }))).as_deref(),
        Some("Remember 4817. Reply ok.")
    );
    assert_eq!(
        excerpt(&req, &step(json!({ "reads": "all_messages" }))).as_deref(),
        Some("Remember 4817. Reply ok.\n\nWhat number?")
    );
}

#[test]
fn the_system_prompt_is_read_only_when_the_step_asks_for_it() {
    let mut g = GenerateRequest::new("fast");
    g.system = vec![Block::text("You are a support agent.")];
    g.messages = vec![Message::user("Where is my order?")];
    let req = Request::Generate(g);
    assert_eq!(
        excerpt(&req, &step(json!({}))).as_deref(),
        Some("Where is my order?")
    );
    assert_eq!(
        excerpt(&req, &step(json!({ "system": true }))).as_deref(),
        Some("System prompt:\nYou are a support agent.\n\nUser:\nWhere is my order?")
    );
}

#[test]
fn a_request_without_text_of_the_users_reads_nothing() {
    assert_eq!(excerpt(&chat(vec![]), &step(json!({}))), None);
    assert_eq!(
        excerpt(
            &chat(vec![user(vec![Block::text(
                "<system-reminder>x</system-reminder>"
            )])]),
            &step(json!({}))
        ),
        None
    );
    assert_eq!(
        excerpt(&chat(vec![user(vec![tool_result()])]), &step(json!({}))),
        None
    );
    let embed = Request::Embed(kaeso_kpp::EmbedRequest::new(
        "e",
        vec![kaeso_kpp::EmbedInput::Text("hi".to_owned())],
    ));
    assert_eq!(excerpt(&embed, &step(json!({}))), None);
}

#[test]
fn a_token_count_reads_the_text_its_request_will_send() {
    let count = match chat(vec![Message::user("hi")]) {
        Request::Generate(g) => Request::CountTokens(g),
        _ => unreachable!(),
    };
    assert_eq!(excerpt(&count, &step(json!({}))).as_deref(), Some("hi"));
}

#[test]
fn a_long_text_keeps_its_start_and_mostly_its_end() {
    let text = format!(
        "{}{}{}",
        "a".repeat(5_000),
        "b".repeat(5_000),
        "c".repeat(5_000)
    );
    let req = chat(vec![Message::user(text.clone())]);
    let read = excerpt(&req, &step(json!({ "max_input_tokens": 100 }))).unwrap();
    assert!(read.len() <= 400, "{}", read.len());
    assert!(read.starts_with("aaaa"));
    assert!(read.ends_with("cccc"));
    assert!(read.contains(CUT));
    let head = read.split(CUT).next().unwrap();
    assert!(head.len() < 400 / 3, "{}", head.len());
    assert_eq!(cut("short", 400), "short");
}

#[test]
fn a_cut_never_splits_a_character() {
    let text = "ü".repeat(1_000);
    for budget in [10, 11, 99, 100, 101, 1_999] {
        let out = cut(&text, budget);
        assert!(
            out.len() <= budget.max(CUT.len()),
            "{budget}: {}",
            out.len()
        );
        assert!(out.chars().all(|c| c == 'ü' || CUT.contains(c)));
    }
}

#[test]
fn only_a_whole_tagged_element_counts_as_wrapped() {
    assert!(wrapped("<system-reminder>\nx\n</system-reminder>"));
    assert!(wrapped("<environment_context>\n</environment_context>"));
    assert!(wrapped("<note kind=\"a\">x</note>"));
    assert!(!wrapped("<b>bold</b> and more"));
    assert!(!wrapped("Use <div> tags </div>"));
    assert!(!wrapped("<>x</>"));
    assert!(!wrapped("<br/>"));
    assert!(!wrapped("plain"));
}

#[test]
fn the_question_offers_every_label_with_its_description() {
    let s = step(json!({}));
    let asked = question(
        &s,
        "perplexity/pplx-decider-flash-v1.2",
        "Prove it.".to_owned(),
    );
    assert_eq!(asked.validate(), Ok(()));
    assert_eq!(
        serde_json::to_value(&asked).unwrap(),
        json!({
            "model": "perplexity/pplx-decider-flash-v1.2",
            "input": { "text": "Prove it." },
            "questions": [{
                "name": "label",
                "instructions": { "text": "How hard is it?" },
                "kind": { "choice": { "options": [
                    { "value": { "text": "simple" }, "description": { "text": "Short answers." } },
                    { "value": { "text": "complex" }, "description": { "text": "Code and proofs." } }
                ] } }
            }]
        })
    );
}

#[test]
fn an_answer_names_its_option_and_probabilities() {
    let s = step(json!({}));
    let reply = |value: AnswerValue| DecideResponse::new("m", vec![KppAnswer::new(value)]);
    assert_eq!(
        answer(
            &s,
            &reply(AnswerValue::Choice(ChoiceAnswer::new(
                1,
                vec![Some(0.0912), Some(0.9088)]
            )))
        ),
        Ok(Answer {
            option: 1,
            basis_points: vec![Some(912), Some(9088)]
        })
    );
    let partly = answer(
        &s,
        &reply(AnswerValue::Choice(ChoiceAnswer::new(0, vec![Some(1.7)]))),
    )
    .unwrap();
    assert_eq!(partly.basis_points, vec![Some(10_000), None]);
    assert_eq!(partly.probability(0), Some(1.0));
    assert_eq!(partly.probability(1), None);
    assert_eq!(
        answer(&s, &reply(AnswerValue::Refusal(Refusal::new()))),
        Err(Unclassified::Refused)
    );
    assert_eq!(
        answer(
            &s,
            &reply(AnswerValue::Choice(ChoiceAnswer::new(2, vec![])))
        ),
        Err(Unclassified::Failed)
    );
    assert_eq!(
        answer(&s, &DecideResponse::new("m", vec![])),
        Err(Unclassified::Failed)
    );
}

#[test]
fn the_cache_key_changes_with_what_the_model_is_asked_and_who_asks_only() {
    let project = Uuid::from_u128(5);
    let ada = [Some(Uuid::from_u128(20)), Some(Uuid::from_u128(21)), None];
    let base = fingerprint(project, ada, &step(json!({})), "Prove it.");
    assert_eq!(base.len(), 64);
    assert_eq!(
        base,
        fingerprint(project, ada, &step(json!({})), "Prove it.")
    );
    let mut sure = step(json!({}));
    sure.branches[0].min_probability = Some(90);
    sure.branches[1].step = Step::model(CatalogueModelId::from_uuid(Uuid::from_u128(7)));
    sure.timeout_ms = 300;
    assert_eq!(base, fingerprint(project, ada, &sure, "Prove it."));
    for other in [
        fingerprint(Uuid::from_u128(6), ada, &step(json!({})), "Prove it."),
        fingerprint(project, ada, &step(json!({})), "Prove it!"),
        fingerprint(
            project,
            [Some(Uuid::from_u128(20)), Some(Uuid::from_u128(22)), None],
            &step(json!({})),
            "Prove it.",
        ),
        fingerprint(
            project,
            [Some(Uuid::from_u128(23)), Some(Uuid::from_u128(21)), None],
            &step(json!({})),
            "Prove it.",
        ),
        fingerprint(
            project,
            [Some(Uuid::from_u128(20)), None, Some(Uuid::from_u128(21))],
            &step(json!({})),
            "Prove it.",
        ),
        fingerprint(
            project,
            ada,
            &step(json!({ "question": "Which?" })),
            "Prove it.",
        ),
        {
            let mut s = step(json!({}));
            s.branches[0].description = "Small talk.".to_owned();
            fingerprint(project, ada, &s, "Prove it.")
        },
        {
            let mut s = step(json!({}));
            s.model = CatalogueModelId::from_uuid(Uuid::from_u128(101));
            fingerprint(project, ada, &s, "Prove it.")
        },
    ] {
        assert_ne!(base, other);
    }
}
