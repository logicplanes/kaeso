use std::sync::Arc;

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;

use super::body_timeout::{self, BodyWaits};
use super::cors::{self, Cors};
use super::{request_id, robots, secure_headers};

/// What every request passes on its way in and every answer on its way out, whichever route it
/// has. One layer does it: each layer of its own would box the request and the answer again.
#[derive(Clone, Debug)]
pub struct Around {
    pub waits: BodyWaits,
    /// `None` where no web app may call the model API.
    pub cors: Option<Arc<Cors>>,
    pub https: bool,
}

pub async fn middleware(State(around): State<Around>, req: Request, next: Next) -> Response {
    let served =
        |req| request_id::within_request(req, |req| body_timeout::reading(around.waits, req, next));
    let mut resp = match &around.cors {
        Some(cors) => cors::answering(cors, req, served).await,
        None => served(req).await,
    };
    robots::noindex(resp.headers_mut());
    secure_headers::add(resp.headers_mut(), around.https);
    resp
}
