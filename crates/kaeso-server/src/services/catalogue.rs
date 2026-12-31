use std::sync::Arc;

use kaeso_core::catalogue::resolve::{Catalogue, Resolved};
use kaeso_core::catalogue::{self as core, Effective, prices};
use kaeso_core::providers::OrgProviders;
use kaeso_store::StoreError;
use kaeso_store::pg::catalogue::{self, ProjectModels};
use uuid::Uuid;

use crate::reads::PgReads;
use crate::state::{AppState, CoreState};

/// How many projects' models are read at a time where an answer covers an organization, so that
/// those of a large one aren't all held at once.
pub const PROJECTS_AT_ONCE: usize = 100;

pub async fn project_models(
    state: &CoreState,
    project: Uuid,
) -> Result<Arc<ProjectModels>, StoreError> {
    state.reads.models(project).await
}

impl PgReads {
    pub(crate) async fn read_models(
        &self,
        project: Uuid,
    ) -> Result<Arc<ProjectModels>, StoreError> {
        let pg = self.pg.clone();
        let now = self.clock.now();
        let found = self
            .caches
            .project_models
            .get_or_refresh(&project.to_string(), move || async move {
                let mut conn = pg.acquire().await?;
                catalogue::project_models(&mut conn, project, now)
                    .await
                    .map(Some)
            })
            .await?;
        Ok(found.unwrap_or_default())
    }
}

pub async fn project_models_for(
    state: &CoreState,
    project: Uuid,
    key: Option<Uuid>,
    service_account: Option<Uuid>,
) -> Result<Arc<ProjectModels>, StoreError> {
    let models = project_models(state, project).await?;
    if models.knows(key, service_account) {
        return Ok(models);
    }
    state.reads.models_now(project).await
}

pub async fn forget(state: &AppState, project: Uuid) {
    state
        .caches
        .project_models
        .invalidate(&project.to_string())
        .await;
}

/// The values a request to `entry` uses now, its prices those the project pays: the project's
/// own price, else KPMR's. Every cost Kaeso works out starts here.
pub fn effective(
    state: &CoreState,
    entry: &core::Entry,
    providers: &OrgProviders,
) -> Option<Effective> {
    let loaded = state.kpmr.current();
    let providers = crate::services::custom_providers::in_effect(state, providers);
    let mut eff = core::effective(entry, &loaded.snapshot, providers)?;
    if let Some(schedule) = &entry.prices {
        let in_force = schedule.at(state.clock.now());
        if let Some(own) = in_force.model.and_then(|v| v.prices.as_ref()) {
            eff.by_hand = own.clone();
        }
        let fields = std::mem::take(&mut eff.fields);
        let (fields, origin) = prices::apply(fields, in_force, |p| {
            if p.currency.is_some() {
                p.in_usd(&crate::services::exchange_rates::book(state))
            } else {
                p
            }
        });
        eff.fields = fields;
        eff.price = origin;
    }
    Some(eff)
}

/// What a request costs at `model`, which answered it in place of the router or the model it was
/// sent to: KPMR's prices of that model, at the `share` of them the project pays.
pub fn prices_of(
    state: &CoreState,
    provider: &str,
    model: &str,
    share: Option<rust_decimal::Decimal>,
) -> Option<core::Fields> {
    let loaded = state.kpmr.current();
    let listed = core::Fields::from_kpmr(loaded.snapshot.model(provider, model)?);
    let prices = share.map_or_else(|| listed.clone(), |s| listed.scaled(s));
    Some(prices.prices_only()).filter(core::Fields::sets_a_price)
}

/// Where a job's prices came from, as its row keeps it; `None` for a job started before Kaeso
/// kept it.
pub fn stored_origin(stored: Option<&serde_json::Value>) -> Option<prices::PriceOrigin> {
    stored.and_then(|v| serde_json::from_value(v.clone()).ok())
}

/// The prices a job, a batch or a log entry was stored with, also when a newer release stored
/// them.
pub fn stored_prices(stored: Option<&serde_json::Value>) -> Option<core::Fields> {
    stored.and_then(|v| kaeso_core::stored::read(v.clone()).ok())
}

pub fn request_name(entry: &core::Entry, catalogue: &Catalogue) -> String {
    match catalogue.resolve(&entry.model_id) {
        Ok(Resolved::Model(found, _)) if found.id == entry.id => entry.model_id.clone(),
        _ => format!("{}/{}", entry.provider, entry.model_id),
    }
}

#[cfg(test)]
mod tests {
    use kaeso_core::catalogue::resolve::Alias;

    use super::*;

    fn entry(provider: &str, model: &str) -> core::Entry {
        core::Entry {
            id: Uuid::now_v7(),
            provider: provider.into(),
            model_id: model.into(),
            overrides: core::Fields::default(),
            custom: false,
            delisted: false,
            last_known: None,
            availability: None,
            availability_checked_at: None,
            target: None,
            prices: None,
        }
    }

    #[test]
    fn a_job_a_newer_release_started_keeps_its_prices() {
        let stored = serde_json::json!({ "input_price": "2.5", "price_of_tomorrow": "9" });
        assert!(serde_json::from_value::<core::Fields>(stored.clone()).is_err());
        let prices = stored_prices(Some(&stored)).unwrap();
        assert_eq!(prices.input_price, "2.5".parse().ok());
        assert_eq!(stored_prices(None), None);
    }

    #[test]
    fn a_name_that_resolves_elsewhere_is_sent_with_its_provider() {
        for (routed, direct) in [
            (
                entry("togetherai", "openai/gpt-oss-120b"),
                entry("openai", "gpt-oss-120b"),
            ),
            (
                entry("togetherai", "deepseek/deepseek-chat"),
                entry("deepseek", "deepseek-chat"),
            ),
            (
                entry("openrouter", "openai/gpt-4o"),
                entry("openai", "gpt-4o"),
            ),
            (
                entry("vercel", "openai/gpt-5-nano"),
                entry("openai", "gpt-5-nano"),
            ),
        ] {
            let both = Catalogue::new(vec![routed.clone(), direct.clone()], vec![]);
            let routed_name = request_name(&routed, &both);
            assert_eq!(
                routed_name,
                format!("{}/{}", routed.provider, routed.model_id)
            );
            assert_eq!(request_name(&direct, &both), direct.model_id);
            for (e, name) in [(&routed, routed_name), (&direct, direct.model_id.clone())] {
                assert_eq!(both.resolve_model(&name).unwrap().0.id, e.id);
            }
            let only = Catalogue::new(vec![routed.clone()], vec![]);
            assert_eq!(request_name(&routed, &only), routed.model_id);
        }
    }

    #[test]
    fn a_name_several_providers_serve_or_an_alias_takes_is_sent_with_its_provider() {
        let a = entry("openai", "gpt-4o");
        let b = entry("azure", "gpt-4o");
        let c = entry("anthropic", "claude-haiku-4-5");
        let entries = vec![a.clone(), b.clone(), c.clone()];
        let all = Catalogue::new(entries.clone(), vec![]);
        assert_eq!(request_name(&a, &all), "openai/gpt-4o");
        assert_eq!(request_name(&b, &all), "azure/gpt-4o");
        let alias = Alias {
            id: Uuid::now_v7(),
            name: "claude-haiku-4-5".into(),
            route: kaeso_core::catalogue::route::Step::model(
                kaeso_core::id::CatalogueModelId::from_uuid(a.id),
            ),
        };
        assert_eq!(
            request_name(&c, &Catalogue::new(entries, vec![alias])),
            "anthropic/claude-haiku-4-5"
        );
    }
}
