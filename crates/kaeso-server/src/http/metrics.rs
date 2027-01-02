use std::time::Instant;

use axum::extract::{MatchedPath, Request, State};
use axum::http::HeaderName;
use axum::middleware::Next;
use axum::response::Response;

use crate::metrics::Answered;
use crate::model_api::errors::{MODEL_HEADER, PROVIDER_HEADER};
use crate::state::{AppState, CoreState};

const CUSTOM_MODEL: &str = "custom";
static PROVIDER: HeaderName = HeaderName::from_static(PROVIDER_HEADER);
static MODEL: HeaderName = HeaderName::from_static(MODEL_HEADER);

fn surface(path: &str) -> &'static str {
    if path.starts_with("/v1/") || path.starts_with("/v1beta/") || path.starts_with("/v2/") {
        "model_api"
    } else if path.starts_with("/platform/") {
        "platform_api"
    } else if path.starts_with("/ingest/") {
        "ingest"
    } else if path == "/healthz" || path == "/readyz" {
        "health"
    } else {
        "other"
    }
}

fn model_label<'a>(state: &CoreState, provider: &str, model: &'a str) -> &'a str {
    let listed = || {
        let current = state.kpmr.current();
        let provider = current.snapshot.providers.get(provider);
        provider.is_some_and(|p| p.models.contains_key(model))
    };
    if model.is_empty() || listed() {
        model
    } else {
        CUSTOM_MODEL
    }
}

pub async fn middleware(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let surface = surface(req.uri().path());
    let route = req.extensions().get::<MatchedPath>().cloned();
    let started = Instant::now();
    let resp = next.run(req).await;
    let header = |name: &HeaderName| {
        let value = resp.headers().get(name);
        value.and_then(|v| v.to_str().ok()).unwrap_or("")
    };
    let provider = crate::metrics::provider_label(header(&PROVIDER));
    let answered = Answered {
        surface,
        route: route.as_ref().map_or("unmatched", MatchedPath::as_str),
        status: resp.status().as_u16(),
        provider,
        model: model_label(&state, provider, header(&MODEL)),
    };
    let secs = started.elapsed().as_secs_f64();
    state.request_series.answered(answered, secs);
    resp
}

#[cfg(test)]
mod tests {
    use crate::metrics::provider_label;

    #[test]
    fn a_custom_providers_id_never_becomes_a_metrics_label() {
        assert_eq!(provider_label("anthropic"), "anthropic");
        assert_eq!(provider_label(""), "");
        assert_eq!(provider_label("acme-vllm"), "custom");
    }
}
