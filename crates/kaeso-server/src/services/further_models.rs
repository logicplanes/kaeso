//! The models a request names beside its own `model`, such as a gateway's fallbacks or the model of
//! a tool the provider runs ([`kaeso_core::cost::further_models`]), against what the caller may use.

use kaeso_core::catalogue::prices::PriceOrigin;
use kaeso_core::catalogue::resolve::Access;
use kaeso_core::catalogue::{Effective, Entry, Fields};
use kaeso_core::cost::{Further, answers_as};
use kaeso_kpp::{ErrorKind, KppError, RequestKind};
use kaeso_store::pg::catalogue::ProjectModels;
use uuid::Uuid;

use crate::model_api::errors::error;
use crate::model_api::hooks::{Caller, Outcome};
use crate::state::{AppState, CoreState};

/// The further models `named` at `provider` that a request's caller may use.
#[derive(Debug, Default)]
pub struct Usable<'m> {
    /// Their entries in the project's catalogue, each once.
    pub entries: Vec<&'m Entry>,
    /// The first name neither the project nor KPMR knows: it has no price and no limits.
    pub unknown: Option<Further>,
}

/// Refuses the first of the further models `named` at `provider` that the caller may not use. A
/// name nobody knows passes only where the caller may use every model of the project.
pub fn usable<'m>(
    kpmr: &kaeso_core::kpmr::Catalogue,
    models: &'m ProjectModels,
    access: &Access<'_>,
    provider: &str,
    named: Vec<Further>,
) -> Result<Usable<'m>, Further> {
    let limited = access.member.is_some() || access.key.is_some();
    let mut out = Usable::default();
    for further in named {
        if further.narrows && !limited {
            continue;
        }
        let mut in_project = false;
        // A line such as `gpt-latest` calls the same model as the entry of its own.
        let entry = models
            .catalogue
            .entries()
            .iter()
            .filter(|e| e.provider == provider && sent_as(e) == further.model)
            .inspect(|_| in_project = true)
            .filter(|e| access.allows(e.id))
            .min_by_key(|e| e.is_line());
        if let Some(entry) = entry {
            if !out.entries.iter().any(|e| e.id == entry.id) {
                out.entries.push(entry);
            }
            continue;
        }
        if limited || in_project || kpmr.model(provider, &further.model).is_some() {
            return Err(further);
        }
        out.unknown.get_or_insert(further);
    }
    Ok(out)
}

/// The refusal of a further model the caller may not use. Like the one for the request's own
/// `model`, it doesn't tell whether the project has it.
pub fn refusal(further: &Further) -> KppError {
    let field = further.field.clone();
    if further.model.is_empty() {
        return error(
            ErrorKind::InvalidRequest,
            400,
            format!("Kaeso can't tell which models `{field}` names, and you may use only some; name them one by one."),
        )
        .with_param(field);
    }
    error(
        ErrorKind::NotFound,
        404,
        format!(
            "You can't use `{}` in `{field}`; an admin can add it to the project or your models.",
            further.model
        ),
    )
    .with_param(field)
}

// The name the provider gets for the entry, which is what a request names it by there.
fn sent_as(entry: &Entry) -> &str {
    entry
        .overrides
        .upstream_model
        .as_deref()
        .unwrap_or_else(|| entry.called())
}

/// The further models of a request as they answer it.
#[derive(Debug, Default)]
pub struct Named {
    pub models: Vec<Effective>,
    pub unknown: Option<Further>,
}

/// The further models `named` by a request to `entry`; the first one `caller` may not use is
/// refused.
pub fn effective(
    state: &AppState,
    models: &ProjectModels,
    caller: &Caller,
    entry: &Entry,
    named: Vec<Further>,
) -> Result<Named, Further> {
    if named.is_empty() {
        return Ok(Named::default());
    }
    let access = models.access(caller.key_id, caller.user_id, caller.service_account_id);
    let kpmr = state.kpmr.current();
    let usable = usable(&kpmr.snapshot, models, &access, &entry.provider, named)?;
    Ok(Named {
        models: usable
            .entries
            .into_iter()
            .filter(|e| e.id != entry.id)
            .filter_map(|e| super::catalogue::effective(state, e, &models.providers))
            .collect(),
        unknown: usable.unknown,
    })
}

/// A model that may answer a request that names several, with the prices it is then billed at.
#[derive(Clone, Debug)]
pub struct MayAnswer {
    pub catalogue_model_id: Uuid,
    pub model_id: String,
    // The id the provider gets for it, which its reply names.
    pub sent_model: String,
    pub prices: Fields,
    pub price_origin: PriceOrigin,
}

impl MayAnswer {
    pub fn of(model: &Effective, kind: RequestKind) -> MayAnswer {
        MayAnswer {
            catalogue_model_id: model.id,
            model_id: model.model_id.clone(),
            sent_model: model.sent_model().to_owned(),
            prices: if kind == RequestKind::Decide {
                kaeso_core::cost::decision_prices(&model.fields)
            } else {
                model.fields.clone()
            },
            price_origin: model.price.clone(),
        }
    }

    fn is(&self, fits: impl Fn(&str) -> bool) -> bool {
        fits(&self.model_id) || fits(&self.sent_model)
    }
}

// The model whose name it is, else one it is a dated version of, the request's own first.
fn called<'o>(o: &'o Outcome, said: &str) -> Option<&'o MayAnswer> {
    let exact = |name: &str| answers_as(said, name) && answers_as(name, said);
    let models = || o.may_answer.iter();
    models()
        .find(|m| m.is(exact))
        .or_else(|| models().find(|m| m.is(|name| answers_as(said, name))))
}

/// Notes that `model` answered in place of the one the request was sent to, as its provider says:
/// a further model the request names, which it then counts and costs as, or one a router or the
/// provider's own fallback chose. Whether the request counts as another model now.
pub fn answered_by(
    state: &CoreState,
    o: &mut Outcome,
    provider: &str,
    model: String,
    fallback: bool,
) -> bool {
    let by = called(o, &model)
        .filter(|by| Some(by.catalogue_model_id) != o.catalogue_model_id)
        .cloned();
    let counts_as_it = by.is_some();
    let chosen = by.as_ref().map_or(model, |by| by.model_id.clone());
    if let Some(by) = by {
        o.catalogue_model_id = Some(by.catalogue_model_id);
        o.model_id = Some(by.model_id);
        o.line = None;
        o.prices = Some(by.prices);
        o.price_origin = Some(by.price_origin);
    } else if fallback || o.router && !o.prices.as_ref().is_some_and(Fields::sets_a_price) {
        // A router has no price of its own: the request costs what the model it chose does, as does
        // one that a model the project doesn't have answered. The project's percentage goes along;
        // its own prices are the asked model's.
        let share = o.price_origin.as_ref().and_then(|origin| origin.share);
        if share.is_none() {
            o.price_origin = Some(PriceOrigin::default());
        }
        o.prices = super::catalogue::prices_of(state, provider, &chosen, share);
    }
    o.chosen_model = Some(chosen);
    counts_as_it
}

/// Reads from a request's reply which of the models it names answered it, unless its provider said
/// so before. Whether the request counts as another model now.
pub fn note_answering(state: &CoreState, o: &mut Outcome) -> bool {
    if o.may_answer.is_empty() || o.chosen_model.is_some() {
        return false;
    }
    let declined = o
        .usage
        .as_ref()
        .map(kaeso_codecs::anthropic_messages::declined_attempts)
        .unwrap_or_default();
    if !declined.is_empty() {
        let (mut cost, mut unpriced) = (rust_decimal::Decimal::ZERO, false);
        for (model, used) in &declined {
            let prices = called(o, model).map(|m| &m.prices);
            unpriced |= !kaeso_core::cost::is_priced(used, prices, None);
            cost += prices.map_or_else(Default::default, |p| {
                kaeso_core::cost::cost_with_media(used, p, None)
            });
        }
        let media = o.media.get_or_insert_default();
        media.beside += cost;
        media.beside_unpriced |= unpriced;
    }
    let said = o
        .usage
        .as_ref()
        .and_then(kaeso_codecs::anthropic_messages::fallback_that_answered)
        .or_else(|| o.response_model.clone());
    let own = o.catalogue_model_id;
    match said {
        Some(said) if called(o, &said).is_some_and(|by| Some(by.catalogue_model_id) != own) => {
            let provider = o.provider_id().to_owned();
            answered_by(state, o, &provider, said, true)
        }
        _ => false,
    }
}
