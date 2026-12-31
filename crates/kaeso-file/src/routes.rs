use std::collections::{BTreeMap, BTreeSet};

use kaeso_core::catalogue::resolve::{Alias, spelling, validate_alias_name};
use kaeso_core::catalogue::route::{
    AppFormat, BestBranch, BestBy, BestStep, Branch, ClassifyBranch, ClassifyStep, CmpOp,
    ConditionStep, DEFAULT_CLASSIFY_INPUT_TOKENS, DEFAULT_CLASSIFY_TIMEOUT_MS, DEFAULT_QUESTION,
    Failure, Feature, FeatureRule, FormatRule, HeaderOp, HeaderRule, KeyRule,
    MAX_CLASSIFY_INPUT_TOKENS, MAX_CLASSIFY_TIMEOUT_MS, MAX_DEPTH, MAX_INPUT_TOKENS, MAX_RETRIES,
    MAX_TIMEOUT_SECONDS, MIN_CLASSIFY_INPUT_TOKENS, MIN_CLASSIFY_TIMEOUT_MS, Match, ModelStep,
    Reads, Rule, SetOp, SplitBy, SplitStep, Step, TokensRule, UseOp, default_fall_back_on,
};
use kaeso_core::id::{ApiKeyId, CatalogueModelId};
use uuid::Uuid;

use crate::id;
use crate::models::Models;
use crate::problem::Notes;
use crate::reader::{Entry, Table, Text, Value, locate, nearest, not_one_of, shown};

const STEPS: [&str; 5] = ["model", "condition", "split", "best", "classify"];

const RULES: [&str; 5] = ["header", "format", "feature", "input_tokens", "key"];

const OP: &str = "say how it compares.";

const NO_MEMBERS: &str =
    "A Kaeso that runs from a file has no members or service accounts; use a `key` rule.";

pub(crate) fn aliases(
    entries: Vec<Entry<'_, '_>>,
    models: &Models<'_>,
    keys: &BTreeMap<&str, ApiKeyId>,
    notes: &mut Notes,
) -> Vec<Alias> {
    let mut read = Vec::with_capacity(entries.len());
    let mut spelled = BTreeSet::new();
    for mut entry in entries {
        if let Err(why) = validate_alias_name(entry.name.value) {
            notes.error(&entry.name.at, format!("An alias {why}."));
        }
        if !spelled.insert(spelling(entry.name.value)) {
            notes.error(
                &entry.name.at,
                "Another alias differs from this name only in case, `_` or `-`; choose another name.",
            );
        }
        let route = entry.table.get("route");
        if route.is_none() {
            entry.table.missing(
                "route",
                "say what a request does, such as `{ type = \"model\", model = \"…\" }`.",
                notes,
            );
        }
        entry.table.finish(notes);
        let Some(value) = route else {
            continue;
        };
        let step = Reader { models, keys }.step(value, 1, notes);
        for problem in step.problems(&|id| models.known(id)) {
            let path = problem.param.strip_prefix("route").unwrap_or_default();
            let at = locate(value, path.trim_start_matches('.'));
            notes.error(&at, problem.message);
        }
        read.push(Alias {
            id: id::of("alias", entry.name.value),
            name: entry.name.value.to_owned(),
            route: step,
        });
    }
    read
}

struct Reader<'a> {
    models: &'a Models<'a>,
    keys: &'a BTreeMap<&'a str, ApiKeyId>,
}

impl Reader<'_> {
    // A step that can't be read was noted, and stands as one that fits, so the steps around it are
    // still checked.
    fn step(&self, value: &Value<'_>, depth: usize, notes: &mut Notes) -> Step {
        self.read_step(value, depth, notes)
            .unwrap_or_else(placeholder)
    }

    fn read_step(&self, value: &Value<'_>, depth: usize, notes: &mut Notes) -> Option<Step> {
        if depth > MAX_DEPTH {
            notes.error(&value.span(), "A route is at most 12 steps deep.");
            return None;
        }
        let mut table = Table::of(value, "a step", notes)?;
        let kind = table.needed("type", "say what the step does, such as `model`.", notes)?;
        let below = depth + 1;
        let step = match kind.value {
            "model" => self.model(&mut table, below, notes).map(Step::Model),
            "condition" => self
                .condition(&mut table, below, notes)
                .map(Step::Condition),
            "split" => self.split(&mut table, below, notes).map(Step::Split),
            "best" => self.best(&mut table, below, notes).map(Step::Best),
            "classify" => self.classify(&mut table, below, notes).map(Step::Classify),
            _ => {
                not_one_of("type", &kind, &STEPS, notes);
                return None;
            }
        };
        table.finish(notes);
        step
    }

    fn needed_step(
        &self,
        table: &mut Table<'_, '_>,
        name: &'static str,
        depth: usize,
        notes: &mut Notes,
    ) -> Box<Step> {
        let Some(value) = table.get(name) else {
            table.missing(name, "give the step that comes next.", notes);
            return Box::new(placeholder());
        };
        Box::new(self.step(value, depth, notes))
    }

    fn fallback(
        &self,
        table: &mut Table<'_, '_>,
        depth: usize,
        notes: &mut Notes,
    ) -> Option<Box<Step>> {
        let value = table.get("fallback")?;
        Some(Box::new(self.step(value, depth, notes)))
    }

    // A name that isn't there is noted once and stands for a model that fits, so the rest of the
    // route is still checked.
    fn model_id(&self, table: &mut Table<'_, '_>, notes: &mut Notes) -> Option<CatalogueModelId> {
        let name = table.needed("model", "name one under `[gateway.models]`.", notes)?;
        let found = self.models.named(&name, notes);
        Some(found.unwrap_or(CatalogueModelId::from_uuid(Uuid::nil())))
    }

    fn model(
        &self,
        table: &mut Table<'_, '_>,
        depth: usize,
        notes: &mut Notes,
    ) -> Option<ModelStep> {
        let model = self.model_id(table, notes);
        let fallback = self.fallback(table, depth, notes);
        let fall_back_on = failures(table, notes);
        let timeout_seconds =
            table.number("timeout_seconds", 1..=i64::from(MAX_TIMEOUT_SECONDS), notes);
        let retries = table.number("retries", 0..=i64::from(MAX_RETRIES), notes);
        Some(ModelStep {
            model: model?,
            fallback,
            fall_back_on,
            timeout_seconds,
            retries,
        })
    }

    fn condition(
        &self,
        table: &mut Table<'_, '_>,
        depth: usize,
        notes: &mut Notes,
    ) -> Option<ConditionStep> {
        let matches = table.needed_word::<Match>("match", "it is `all` or `any`.", notes);
        let rules = table.list("rules", notes);
        if rules.is_none() && table.fields().get("rules").is_none() {
            table.missing("rules", "list 1 to 10 of them.", notes);
        }
        let rules: Option<Vec<Option<Rule>>> =
            rules.map(|items| items.iter().map(|r| self.rule(r, notes)).collect());
        let then = self.needed_step(table, "then", depth, notes);
        let otherwise = self.needed_step(table, "else", depth, notes);
        Some(ConditionStep {
            matches: matches?,
            rules: rules?.into_iter().collect::<Option<_>>()?,
            then,
            otherwise,
        })
    }

    fn rule(&self, value: &Value<'_>, notes: &mut Notes) -> Option<Rule> {
        let mut table = Table::of(value, "a rule", notes)?;
        let field = table.needed("field", "say what it looks at, such as `header`.", notes)?;
        let rule = match field.value {
            "header" => {
                let name = table.needed("name", "name the header in lowercase.", notes);
                let op = table.needed_word::<HeaderOp>("op", OP, notes);
                let value = table.text("value", notes);
                name.zip(op).map(|(name, op)| {
                    Rule::Header(HeaderRule {
                        name: name.value.to_owned(),
                        op,
                        value: value.map(|v| v.value.to_owned()),
                    })
                })
            }
            "format" => {
                let op = table.needed_word::<SetOp>("op", OP, notes);
                let value = table.words::<AppFormat>("value", notes);
                needs_value(&table, notes);
                op.zip(value)
                    .map(|(op, value)| Rule::Format(FormatRule { op, value }))
            }
            "feature" => {
                let op = table.needed_word::<UseOp>("op", OP, notes);
                let value = table.word::<Feature>("value", notes);
                needs_value(&table, notes);
                op.zip(value)
                    .map(|(op, value)| Rule::Feature(FeatureRule { op, value }))
            }
            "input_tokens" => {
                let op = table.needed_word::<CmpOp>("op", OP, notes);
                let most = i64::try_from(MAX_INPUT_TOKENS).unwrap_or(i64::MAX);
                let value = table.number("value", 1..=most, notes);
                needs_value(&table, notes);
                op.zip(value)
                    .map(|(op, value)| Rule::InputTokens(TokensRule { op, value }))
            }
            "key" => {
                let op = table.needed_word::<SetOp>("op", OP, notes);
                let names = table.texts("value", notes);
                needs_value(&table, notes);
                let value: Option<Vec<ApiKeyId>> = names.and_then(|names| {
                    let found: Vec<Option<ApiKeyId>> = names
                        .iter()
                        .map(|n| key_named(n, self.keys, notes))
                        .collect();
                    found.into_iter().collect()
                });
                op.zip(value)
                    .map(|(op, value)| Rule::Key(KeyRule { op, value }))
            }
            "member" | "service_account" => {
                notes.error(&field.at, NO_MEMBERS);
                return None;
            }
            _ => {
                not_one_of("field", &field, &RULES, notes);
                return None;
            }
        };
        table.finish(notes);
        rule
    }

    fn split(
        &self,
        table: &mut Table<'_, '_>,
        depth: usize,
        notes: &mut Notes,
    ) -> Option<SplitStep> {
        let by =
            table.needed_word::<SplitBy>("by", "it is `request`, `caller` or `header`.", notes);
        let header = table.text("header", notes);
        let branches = branches(table, notes, |branch, notes| {
            let weight = branch.number::<u8>("weight", 1..=99, notes);
            if branch.fields().get("weight").is_none() {
                branch.missing("weight", "give its share in percent.", notes);
            }
            let step = self.needed_step(branch, "step", depth, notes);
            Some(Branch {
                weight: weight?,
                step: *step,
            })
        });
        Some(SplitStep {
            by: by?,
            header: header.map(|h| h.value.to_owned()),
            branches: branches?,
        })
    }

    fn best(&self, table: &mut Table<'_, '_>, depth: usize, notes: &mut Notes) -> Option<BestStep> {
        let by = table.needed_word::<BestBy>(
            "by",
            "it is `latency`, `throughput`, `cost` or `least_busy`.",
            notes,
        );
        let branches = branches(table, notes, |branch, notes| {
            let step = self.needed_step(branch, "step", depth, notes);
            Some(BestBranch { step: *step })
        });
        let fallback = self.fallback(table, depth, notes);
        let fall_back_on = failures(table, notes);
        Some(BestStep {
            by: by?,
            branches: branches?,
            fallback,
            fall_back_on,
        })
    }

    fn classify(
        &self,
        table: &mut Table<'_, '_>,
        depth: usize,
        notes: &mut Notes,
    ) -> Option<ClassifyStep> {
        let model = self.model_id(table, notes);
        if model.is_some_and(|m| self.models.labels_nothing(m)) {
            notes.warning(
                &table.place("model"),
                "The model data says this model answers no decision questions, so every request takes `else`.",
            );
        }
        let question = table.text("question", notes);
        let branches = branches(table, notes, |branch, notes| {
            let label = branch.needed("label", "give the answer that takes it.", notes);
            let description = branch.needed("description", "say what makes a request fit.", notes);
            let min_probability = branch.number("min_probability", 1..=99, notes);
            let step = self.needed_step(branch, "step", depth, notes);
            Some(ClassifyBranch {
                label: label?.value.to_owned(),
                description: description?.value.to_owned(),
                min_probability,
                step: *step,
            })
        });
        let otherwise = self.needed_step(table, "else", depth, notes);
        let reads = table.word::<Reads>("reads", notes).unwrap_or_default();
        let system = table.flag("system", notes).unwrap_or(false);
        let max_input_tokens = table
            .number(
                "max_input_tokens",
                i64::from(MIN_CLASSIFY_INPUT_TOKENS)..=i64::from(MAX_CLASSIFY_INPUT_TOKENS),
                notes,
            )
            .unwrap_or(DEFAULT_CLASSIFY_INPUT_TOKENS);
        let timeout_ms = table
            .number(
                "timeout_ms",
                i64::from(MIN_CLASSIFY_TIMEOUT_MS)..=i64::from(MAX_CLASSIFY_TIMEOUT_MS),
                notes,
            )
            .unwrap_or(DEFAULT_CLASSIFY_TIMEOUT_MS);
        Some(ClassifyStep {
            model: model?,
            question: question.map_or(DEFAULT_QUESTION, |q| q.value).to_owned(),
            branches: branches?,
            otherwise,
            reads,
            system,
            max_input_tokens,
            timeout_ms,
        })
    }
}

fn placeholder() -> Step {
    Step::model(CatalogueModelId::from_uuid(Uuid::nil()))
}

fn failures(table: &mut Table<'_, '_>, notes: &mut Notes) -> BTreeSet<Failure> {
    table
        .words::<Failure>("fall_back_on", notes)
        .map_or_else(default_fall_back_on, BTreeSet::from_iter)
}

fn needs_value(table: &Table<'_, '_>, notes: &mut Notes) {
    if table.fields().get("value").is_none() {
        table.missing("value", "give what it compares with.", notes);
    }
}

fn branches<B>(
    table: &mut Table<'_, '_>,
    notes: &mut Notes,
    mut read: impl FnMut(&mut Table<'_, '_>, &mut Notes) -> Option<B>,
) -> Option<Vec<B>> {
    if table.fields().get("branches").is_none() {
        table.missing("branches", "list 2 to 8 of them.", notes);
    }
    let items = table.list("branches", notes)?;
    let mut branches = Vec::with_capacity(items.len());
    for item in items {
        let Some(mut branch) = Table::of(item, "a branch", notes) else {
            branches.push(None);
            continue;
        };
        branches.push(read(&mut branch, notes));
        branch.finish(notes);
    }
    branches.into_iter().collect()
}

pub(crate) fn key_named(
    name: &Text<'_>,
    keys: &BTreeMap<&str, ApiKeyId>,
    notes: &mut Notes,
) -> Option<ApiKeyId> {
    let found = keys.get(name.value).copied();
    if found.is_none() {
        let given = shown(name.value).unwrap_or_else(|| "This".to_owned());
        let message = match nearest(name.value, keys.keys().copied()) {
            Some(near) => {
                format!("{given} isn't a key under `[gateway.keys]`; did you mean `{near}`?")
            }
            None => format!("{given} isn't a key under `[gateway.keys]`."),
        };
        notes.error(&name.at, message);
    }
    found
}
