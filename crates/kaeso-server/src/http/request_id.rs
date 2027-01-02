use axum::extract::Request;
use axum::http::HeaderValue;
use axum::response::Response;
use kaeso_core::id::RequestId;
use tracing::Instrument;

pub const HEADER: &str = "kaeso-request-id";

tokio::task_local! {
    static CURRENT: RequestId;
}

pub fn current() -> Option<RequestId> {
    CURRENT.try_with(|id| *id).ok()
}

/// Runs `work` as part of the current request, in its span and with its id, for work moved to a
/// task of its own.
pub fn within<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let span = tracing::Span::current();
    let id = current();
    async move {
        match id {
            Some(id) => CURRENT.scope(id, work.instrument(span)).await,
            None => work.instrument(span).await,
        }
    }
}

/// Answers `req` through `served` under an id and a span of its own.
pub async fn within_request<F: Future<Output = Response>>(
    mut req: Request,
    served: impl FnOnce(Request) -> F,
) -> Response {
    let id = RequestId::new();
    let shown = id.to_string();
    req.extensions_mut().insert(id);
    let span = tracing::info_span!(
        "request",
        request_id = %shown,
        method = %req.method(),
        route = tracing::field::Empty,
        org = tracing::field::Empty,
        project = tracing::field::Empty,
        key = tracing::field::Empty,
        status = tracing::field::Empty,
    );
    let mut response = CURRENT
        .scope(id, served(req).instrument(span.clone()))
        .await;
    span.record("status", response.status().as_u16());
    if let Ok(value) = HeaderValue::try_from(shown) {
        response.headers_mut().insert(HEADER, value);
    }
    response
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use axum::body::Body;
    use serde_json::Value;

    use super::*;

    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<u8>>>);

    impl Write for Lines {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_line_logged_while_a_request_is_served_names_the_request() {
        let lines = Lines::default();
        let writer = lines.clone();
        let logger = tracing_subscriber::fmt()
            .json()
            .with_writer(move || writer.clone())
            .finish();
        let _logging = tracing::subscriber::set_default(logger);
        let request = Request::builder()
            .method("DELETE")
            .uri("/v1/models")
            .body(Body::empty())
            .unwrap();
        let reply = within_request(request, |req| async move {
            assert_eq!(req.extensions().get::<RequestId>().copied(), current());
            tokio::task::yield_now().await;
            tracing::Span::current().record("route", "/v1/models");
            tracing::info!("served");
            Response::new(Body::empty())
        })
        .await;
        tracing::info!("over");
        assert_eq!(current(), None);

        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        let logged: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let span = &logged[0]["span"];
        assert_eq!(span["name"], "request");
        assert_eq!(span["method"], "DELETE");
        assert_eq!(span["route"], "/v1/models");
        assert_eq!(
            span["request_id"].as_str(),
            reply.headers()[HEADER].to_str().ok()
        );
        assert!(logged[1].get("span").is_none(), "{text}");
    }
}
