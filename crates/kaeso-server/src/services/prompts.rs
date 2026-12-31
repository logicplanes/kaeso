use std::sync::Arc;

use axum::http::HeaderMap;
use kaeso_core::id::PromptId;
use kaeso_core::prompts::{self as core, BadValues, Pick, Template, Unfilled, Values};
use kaeso_kpp::{DialectId, ErrorKind, GenerateRequest, KppError, Request};
use kaeso_store::StoreError;
use kaeso_store::pg::prompts as store;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model_api::errors::{self, error};
use crate::reads::PgReads;
use crate::state::{AppState, CoreState};

pub const PROMPT_HEADER: &str = "kaeso-prompt";
pub const VARIABLES_HEADER: &str = "kaeso-prompt-variables";

/// What a request needs of a prompt to pick a version: its labels and highest version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    pub id: Uuid,
    pub name: String,
    pub latest: i32,
    pub labels: Vec<(String, i32)>,
}

/// The prompt a request was filled in from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub prompt_id: Uuid,
    pub name: String,
    pub version: i32,
    /// The values the request gave the variables, as a JSON object; kept with the request's
    /// content.
    pub variables: Option<String>,
}

fn head_key(project: Uuid, name_or_id: &str) -> String {
    format!("{project}:{name_or_id}")
}

/// Forgets what the gateways hold of a prompt after it changed.
pub async fn forget(state: &AppState, project: Uuid, id: Uuid, name: &str) {
    let heads = &state.caches.prompt_heads;
    heads.invalidate(&head_key(project, name)).await;
    heads
        .invalidate(&head_key(project, &PromptId::from_uuid(id).to_string()))
        .await;
}

async fn head(
    state: &CoreState,
    project: Uuid,
    name_or_id: &str,
) -> Result<Option<Head>, StoreError> {
    let found = state.reads.prompt_head(project, name_or_id).await?;
    Ok(found.map(|h| (*h).clone()))
}

#[derive(Deserialize)]
struct Labelled {
    label: String,
    version: i32,
}

async fn template(
    state: &CoreState,
    prompt: Uuid,
    version: i32,
) -> Result<Option<Template>, StoreError> {
    let found = state.reads.prompt_version(prompt, version).await?;
    Ok(found.map(|t| (*t).clone()))
}

impl PgReads {
    pub(crate) async fn read_prompt_head(
        &self,
        project: Uuid,
        name_or_id: &str,
    ) -> Result<Option<Arc<Head>>, StoreError> {
        let by_id = name_or_id.parse::<PromptId>().ok().map(|id| id.uuid());
        let name = name_or_id.to_owned();
        let pg = self.pg.clone();
        self.caches
            .prompt_heads
            .get_or_refresh(&head_key(project, name_or_id), move || async move {
                let mut db = pg.acquire().await?;
                let id = match by_id {
                    Some(id) => Some(id),
                    None => store::id_by_name(&mut *db, project, &name).await?,
                };
                let Some(id) = id else { return Ok(None) };
                let Some(p) = store::get(&mut *db, project, id).await? else {
                    return Ok(None);
                };
                if p.archived_at.is_some() {
                    return Ok(None);
                }
                let labels = serde_json::from_value::<Vec<Labelled>>(p.labels)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|l| (l.label, l.version))
                    .collect();
                Ok::<_, StoreError>(Some(Head {
                    id: p.id,
                    name: p.name,
                    latest: p.latest,
                    labels,
                }))
            })
            .await
    }

    // Versions never change, so their entries are never invalidated.
    pub(crate) async fn read_prompt_version(
        &self,
        prompt: Uuid,
        version: i32,
    ) -> Result<Option<Arc<Template>>, StoreError> {
        let pg = self.pg.clone();
        self.caches
            .prompt_versions
            .get_or_refresh(&format!("{prompt}:{version}"), move || async move {
                let v = store::version(&pg, prompt, version).await?;
                Ok::<_, StoreError>(v.map(|v| stored_template(&v)))
            })
            .await
    }
}

fn production_of(labels: &[(String, i32)]) -> Option<i32> {
    labels
        .iter()
        .find(|(label, _)| label == core::PRODUCTION)
        .map(|(_, version)| *version)
}

/// The prompts that aren't archived and have a `production` version, the one a request that
/// names no version gets, with that version's template.
pub async fn in_production(
    state: &AppState,
    project: Uuid,
) -> Result<Vec<(store::Prompt, Template)>, StoreError> {
    let prompts = store::list(&state.pg, project, false, None, core::PROMPTS_MAX).await?;
    let mut out = Vec::new();
    for p in prompts {
        let labels: Vec<(String, i32)> = serde_json::from_value::<Vec<Labelled>>(p.labels.clone())
            .unwrap_or_default()
            .into_iter()
            .map(|l| (l.label, l.version))
            .collect();
        let Some(version) = production_of(&labels) else {
            continue;
        };
        if let Some(t) = template(state, p.id, version).await? {
            out.push((p, t));
        }
    }
    Ok(out)
}

/// One prompt's `production` version by the prompt's name.
pub async fn production(
    state: &CoreState,
    project: Uuid,
    name: &str,
) -> Result<Option<Template>, StoreError> {
    if !core::valid_name(name) {
        return Ok(None);
    }
    let Some(head) = head(state, project, name).await? else {
        return Ok(None);
    };
    match production_of(&head.labels) {
        Some(version) => template(state, head.id, version).await,
        None => Ok(None),
    }
}

pub fn stored_template(v: &store::Version) -> Template {
    Template {
        messages: serde_json::from_value(v.messages.clone()).unwrap_or_default(),
        variables: serde_json::from_value(v.variables.clone()).unwrap_or_default(),
        settings: serde_json::from_value(v.settings.clone()).unwrap_or_default(),
    }
}

fn refused(message: impl Into<String>, param: &str) -> KppError {
    error(ErrorKind::InvalidRequest, 400, message).with_param(param)
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Result<Option<&'a str>, KppError> {
    match headers.get(name) {
        None => Ok(None),
        Some(v) => v.to_str().map(Some).map_err(|_| {
            refused(
                format!(
                    "The header `{name}` holds only ASCII; write other characters as `\\u` escapes."
                ),
                name,
            )
        }),
    }
}

/// Where a request names its prompt, for the errors that point there.
#[derive(Clone, Copy)]
enum Place {
    Header,
    Responses,
}

impl Place {
    fn version(self) -> &'static str {
        match self {
            Place::Header => PROMPT_HEADER,
            Place::Responses => "prompt.version",
        }
    }

    fn variables(self) -> &'static str {
        match self {
            Place::Header => VARIABLES_HEADER,
            Place::Responses => "prompt.variables",
        }
    }
}

struct Asked {
    from: Place,
    name: String,
    pick: Pick,
    values: Values,
}

fn values(from: Place, read: Result<Values, BadValues>) -> Result<Values, KppError> {
    let param = from.variables();
    read.map_err(|bad| match bad {
        BadValues::NotAnObject => refused(
            format!("`{param}` must be a JSON object of strings."),
            param,
        ),
        BadValues::NotAString(name) => refused(
            format!("The variable `{name}` needs a string value."),
            &format!("{param}.{name}"),
        ),
        BadValues::TooLong(name) => refused(
            format!("The value of `{name}` is longer than 64 KiB."),
            &format!("{param}.{name}"),
        ),
    })
}

fn from_header(headers: &HeaderMap) -> Result<Option<Asked>, KppError> {
    let variables = header(headers, VARIABLES_HEADER)?;
    let Some(value) = header(headers, PROMPT_HEADER)? else {
        return match variables {
            Some(_) => Err(refused(
                "`kaeso-prompt-variables` goes with `kaeso-prompt`; name the prompt too.",
                VARIABLES_HEADER,
            )),
            None => Ok(None),
        };
    };
    let Some((name, pick)) = core::parse_header(value) else {
        return Err(refused(
            "Name a prompt in `kaeso-prompt` as `name`, `name@3` or `name@label`.",
            PROMPT_HEADER,
        ));
    };
    let values = match variables {
        Some(json) => values(Place::Header, Values::parse(json))?,
        None => Values::default(),
    };
    Ok(Some(Asked {
        from: Place::Header,
        name: name.to_owned(),
        pick,
        values,
    }))
}

/// A Responses `prompt` that names a prompt of the library, by name or id.
fn ours(reference: &kaeso_codecs::openai_responses::PromptReference) -> bool {
    core::valid_name(&reference.id) || reference.id.parse::<PromptId>().is_ok()
}

/// Fills the prompt a request names into it, before anything reads the request: the prompt the
/// `kaeso-prompt` header names, or an OpenAI Responses `prompt` that names one of the project's.
/// Any other Responses `prompt` goes on to the provider as written.
pub async fn apply(
    state: &CoreState,
    project: Uuid,
    ingress: DialectId,
    headers: &HeaderMap,
    req: &mut Request,
) -> Result<Option<Applied>, KppError> {
    let asked_by_header = from_header(headers)?;
    let g = match req {
        Request::Generate(g) | Request::CountTokens(g) => g,
        _ if asked_by_header.is_some() => {
            return Err(refused(
                "Prompts fill in requests that generate text; leave out `kaeso-prompt`.",
                PROMPT_HEADER,
            ));
        }
        _ => return Ok(None),
    };
    let reference = if ingress == DialectId::OpenAiResponses {
        kaeso_codecs::openai_responses::prompt_reference(g)?.filter(ours)
    } else {
        None
    };
    let reference = match reference {
        Some(r) => found(state, project, &r.id).await?.map(|head| (r, head)),
        None => None,
    };
    let (asked, head) = match (asked_by_header, reference) {
        (Some(_), Some(_)) => {
            return Err(refused(
                "Name the prompt in `prompt` or in `kaeso-prompt`, not both.",
                PROMPT_HEADER,
            ));
        }
        (Some(asked), None) => {
            let head = found(state, project, &asked.name).await?.ok_or_else(|| {
                refused(
                    format!("No prompt of this project is named `{}`.", asked.name),
                    PROMPT_HEADER,
                )
            })?;
            (asked, head)
        }
        (None, Some((r, head))) => {
            let pick = match r.version.as_deref() {
                None => Pick::default(),
                Some(v) => Pick::parse(v).ok_or_else(|| {
                    refused(
                        "`prompt.version` is a version number or a label.",
                        "prompt.version",
                    )
                })?,
            };
            let values = match &r.variables {
                Some(v) => values(Place::Responses, Values::of(v))?,
                None => Values::default(),
            };
            let asked = Asked {
                from: Place::Responses,
                name: r.id,
                pick,
                values,
            };
            (asked, head)
        }
        (None, None) => return Ok(None),
    };
    let version = pick(&head, &asked)?;
    let template = template(state, head.id, version)
        .await
        .map_err(unavailable)?
        .ok_or_else(|| no_version(&head, &asked))?;
    if matches!(asked.from, Place::Responses) {
        kaeso_codecs::openai_responses::without_prompt(g);
    }
    fill(&template, g, &asked, &head)?;
    let variables = (!asked.values.0.is_empty())
        .then(|| serde_json::to_string(&asked.values.0).ok())
        .flatten();
    Ok(Some(Applied {
        prompt_id: head.id,
        name: head.name,
        version,
        variables,
    }))
}

async fn found(
    state: &CoreState,
    project: Uuid,
    name_or_id: &str,
) -> Result<Option<Head>, KppError> {
    head(state, project, name_or_id).await.map_err(unavailable)
}

fn unavailable(e: StoreError) -> KppError {
    tracing::warn!(error = %e, "cannot read a prompt");
    errors::unavailable("Kaeso can't read its prompts right now; try again shortly.")
}

fn pick(head: &Head, asked: &Asked) -> Result<i32, KppError> {
    let param = asked.from.version();
    let found = match &asked.pick {
        Pick::Latest => (head.latest > 0).then_some(head.latest),
        Pick::Version(n) => (*n <= head.latest).then_some(*n),
        Pick::Label(label) => head
            .labels
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, v)| *v),
    };
    found.ok_or_else(|| match &asked.pick {
        _ if head.latest == 0 => refused(
            format!("The prompt `{}` has no versions yet.", head.name),
            param,
        ),
        Pick::Label(label) if label == core::PRODUCTION => refused(
            format!(
                "No version of `{}` is labelled `production`; name a version or a label.",
                head.name
            ),
            param,
        ),
        Pick::Label(label) => refused(
            format!("No version of `{}` is labelled `{label}`.", head.name),
            param,
        ),
        _ => no_version(head, asked),
    })
}

fn no_version(head: &Head, asked: &Asked) -> KppError {
    refused(
        format!("The prompt `{}` has no such version.", head.name),
        asked.from.version(),
    )
}

fn fill(t: &Template, g: &mut GenerateRequest, asked: &Asked, head: &Head) -> Result<(), KppError> {
    let param = asked.from.variables();
    t.fill(g, &asked.values).map_err(|u| match u {
        Unfilled::Missing(name) => refused(
            format!("The variable `{name}` of `{}` needs a value.", head.name),
            &format!("{param}.{name}"),
        ),
        Unfilled::Unknown(name) => refused(
            format!("The prompt `{}` has no variable `{name}`.", head.name),
            &format!("{param}.{name}"),
        ),
    })
}
