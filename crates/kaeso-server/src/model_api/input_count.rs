use std::sync::Arc;
use std::time::Duration;

use kaeso_codecs::dispatch;
use kaeso_core::providers::ProviderRef;
use kaeso_kpp::{DialectId, KppError, Reply, Request};
use kaeso_upstream::{Call, ResponseBody, Timeouts, UpstreamError};

use super::pipeline::base_url;
use crate::services::credentials::Resolved;
use crate::state::AppState;
use crate::telemetry::Said;

const COUNT_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) struct InputCounter {
    pub(super) state: AppState,
    pub(super) credential: Arc<Resolved>,
    pub(super) provider: ProviderRef,
    pub(super) dialect: DialectId,
    /// The app's request and what was sent of it, one and the same when nothing was changed.
    pub(super) asked: Option<(Arc<Request>, Arc<Request>)>,
    pub(super) platform: Option<crate::services::agent_platform::Egress>,
    pub(super) flags: super::pipeline::ModelFlags,
    pub(super) family: Option<String>,
    pub(super) timeouts: Timeouts,
    pub(super) sent_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Input {
    Counted(u64),
    Estimated(u64),
}

impl Input {
    pub(super) fn tokens(self) -> u64 {
        match self {
            Input::Counted(n) | Input::Estimated(n) => n,
        }
    }
}

fn with_causes(e: &UpstreamError) -> String {
    let mut text = e.to_string();
    let mut cause = std::error::Error::source(e);
    while let Some(c) = cause {
        text.push_str(": ");
        text.push_str(&c.to_string());
        cause = c.source();
    }
    text
}

impl InputCounter {
    pub(super) async fn count(mut self) -> Input {
        let (provider, sent_bytes) = (self.provider.id().to_owned(), self.sent_bytes);
        if let Some((app_req, req)) = self.asked.take() {
            match self.ask_provider(app_req, req).await {
                Ok(n) => return Input::Counted(n),
                Err(e) => tracing::warn!(
                    provider = %provider,
                    error = %Said(&super::pipeline::without_key_fragments(e).message),
                    "cannot count the input of a stream that ended early; estimating it from its size"
                ),
            }
        }
        let bytes = u64::try_from(sent_bytes).unwrap_or(u64::MAX);
        Input::Estimated(kaeso_core::estimate::tokens_of_bytes(bytes))
    }

    async fn ask_provider(self, app_req: Arc<Request>, req: Arc<Request>) -> Result<u64, KppError> {
        let count = |req| match Arc::unwrap_or_clone(req) {
            Request::Generate(g) => Ok(Request::CountTokens(g)),
            _ => Err(KppError::provider("only generations are counted")),
        };
        let changed = !Arc::ptr_eq(&app_req, &req);
        let app_req = changed.then(|| count(app_req)).transpose()?;
        let req = count(req)?;
        let mut ctx = super::pipeline::egress_ctx(
            app_req.as_ref().unwrap_or(&req),
            &self.provider,
            self.dialect,
            req.model(),
            self.flags,
        );
        if let Some(family) = self.family {
            ctx = ctx.with_family(family);
        }
        if let Some(p) = &self.platform {
            ctx = p.apply(ctx);
        }
        let encoded = dispatch::encode_request(self.dialect, &req, &mut ctx)?;
        let rooted;
        let base = match &self.platform {
            Some(p) => &p.base,
            None => base_url(&self.state, &self.provider).ok_or_else(|| {
                KppError::provider(format!("no base URL for `{}`", self.provider.id()))
            })?,
        };
        let base = if self.platform.is_none() && self.provider.from_host_root(self.dialect) {
            rooted = super::media::host_root(base);
            &rooted
        } else {
            base
        };
        let resp = self
            .state
            .upstream
            .send(Call {
                base_url: base,
                auth: self
                    .platform
                    .as_ref()
                    .map_or_else(|| self.provider.auth_for(self.dialect), |p| Some(p.auth)),
                guard: super::pipeline::guard_for(&self.provider),
                credential: self
                    .platform
                    .as_ref()
                    .map_or(&self.credential.secret, |p| &p.secret),
                sigv4: None,
                request: encoded.into(),
                stream: false,
                timeouts: Timeouts {
                    request: self.timeouts.request.min(COUNT_TIMEOUT),
                    ..self.timeouts
                },
                max_body: self.state.config.body_limits.provider_response.as_usize(),
            })
            .await
            .map_err(|e| KppError::provider(with_causes(&e)))?;
        let ResponseBody::Full(body) = resp.body else {
            return Err(KppError::provider("the count arrived as a stream"));
        };
        if !(200..300).contains(&resp.status) {
            return Err(dispatch::decode_error(
                self.dialect,
                resp.status,
                &resp.headers,
                &body,
            ));
        }
        match dispatch::decode_response(self.dialect, resp.status, &resp.headers, &body, &ctx)? {
            Reply::CountTokens(c) => Ok(c.input_tokens),
            _ => Err(KppError::provider(
                "the provider did not answer with a count",
            )),
        }
    }
}
