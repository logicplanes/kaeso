use std::sync::Arc;
use std::task::{Context, Poll};

use axum::extract::Request;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures::future::{Either, Ready, ready};
use tower::{Layer, Service};
use url::Url;

use super::cors::in_scope;
use crate::config::Config;
use crate::model_api;
use crate::platform::error::ApiError;

/// Keeps the model API's own hostname (`api_url`) to the model API, and the model API off the
/// install's (`public_url`) once `public_url_serves_api` is off. The host a request names only
/// ever takes something away: it grants nothing, and no link is built from it.
#[derive(Clone, Debug)]
pub struct ApiHost(Arc<Hosts>);

#[derive(Debug)]
struct Hosts {
    api: String,
    // The install's own hostname, once it stops serving the model API.
    closed: Option<String>,
    api_origin: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    NotTheModelApi,
    MovedToTheApiHost,
}

impl ApiHost {
    /// `None` without an `api_url`, so that such an install does nothing more per request.
    pub fn of(config: &Config) -> Option<ApiHost> {
        let api = config.api_url.as_ref()?;
        Some(ApiHost(Arc::new(Hosts {
            api: url_host(api),
            closed: (!config.public_url_serves_api).then(|| url_host(&config.public_url)),
            api_origin: config.api_origin(),
        })))
    }
}

impl Hosts {
    fn refuses(&self, req: &Request) -> Option<Refused> {
        let model_api = in_scope(req.uri().path());
        if !model_api && names(req, &self.api) {
            return Some(Refused::NotTheModelApi);
        }
        let closed = self.closed.as_deref()?;
        (model_api && names(req, closed)).then_some(Refused::MovedToTheApiHost)
    }

    fn answer(&self, refused: Refused, req: &Request) -> Response {
        match refused {
            Refused::NotTheModelApi => {
                ApiError::NotFound("This address serves only the model API.".into()).into_response()
            }
            Refused::MovedToTheApiHost => {
                model_api::not_at_this_address(req.uri(), req.headers(), &self.api_origin)
            }
        }
    }
}

pub(crate) fn url_host(url: &Url) -> String {
    let host = hostname(url.host_str().unwrap_or_default().as_bytes());
    String::from_utf8_lossy(host).into_owned()
}

// HTTP/2 names the host in `:authority` and HTTP/1.1 in `Host`, or in an absolute request target
// beside it. A request that names two hosts is held to the rules of both.
fn names(req: &Request, host: &str) -> bool {
    let is = |authority: &[u8]| hostname(authority).eq_ignore_ascii_case(host.as_bytes());
    req.uri()
        .authority()
        .is_some_and(|a| is(a.as_str().as_bytes()))
        || req
            .headers()
            .get_all(header::HOST)
            .iter()
            .any(|h| is(h.as_bytes()))
}

// Proxies choose a site by the name alone and pass `Host` on as it came, so neither a port nor
// the final dot of a fully qualified name makes it another host.
fn hostname(authority: &[u8]) -> &[u8] {
    let host = match authority.iter().rposition(|b| *b == b'@') {
        Some(at) => authority.get(at + 1..).unwrap_or_default(),
        None => authority,
    };
    let mut host = match host.iter().rposition(|b| *b == b':' || *b == b']') {
        Some(at) if host.get(at) == Some(&b':') => host.get(..at).unwrap_or_default(),
        _ => host,
    };
    while let Some(rest) = host.strip_suffix(b".") {
        host = rest;
    }
    host
}

impl<S> Layer<S> for ApiHost {
    type Service = ApiHostService<S>;

    fn layer(&self, inner: S) -> ApiHostService<S> {
        ApiHostService {
            hosts: self.0.clone(),
            inner,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ApiHostService<S> {
    hosts: Arc<Hosts>,
    inner: S,
}

impl<S> Service<Request> for ApiHostService<S>
where
    S: Service<Request, Response = Response>,
{
    type Response = Response;
    type Error = S::Error;
    type Future = Either<S::Future, Ready<Result<Response, S::Error>>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), S::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        match self.hosts.refuses(&req) {
            None => Either::Left(self.inner.call(req)),
            Some(refused) => Either::Right(ready(Ok(self.hosts.answer(refused, &req)))),
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;

    use super::*;

    const API: &str = "llm.example.com";
    const PUBLIC: &str = "kaeso.example.com";

    fn hosts(closed: bool) -> Hosts {
        Hosts {
            api: API.to_owned(),
            closed: closed.then(|| PUBLIC.to_owned()),
            api_origin: "https://llm.example.com".to_owned(),
        }
    }

    fn request(uri: &str, hosts: &[&str]) -> Request {
        let mut req = axum::http::Request::builder().uri(uri);
        for h in hosts {
            req = req.header(header::HOST, *h);
        }
        req.body(Body::empty()).unwrap()
    }

    #[test]
    fn a_host_is_compared_without_its_case_port_and_final_dot() {
        for (authority, host) in [
            ("llm.example.com", "llm.example.com"),
            ("llm.example.com:443", "llm.example.com"),
            ("llm.example.com:", "llm.example.com"),
            ("llm.example.com.", "llm.example.com"),
            ("llm.example.com.:8443", "llm.example.com"),
            ("ada@llm.example.com", "llm.example.com"),
            ("[2001:db8::1]:443", "[2001:db8::1]"),
            ("[2001:db8::1]", "[2001:db8::1]"),
            ("", ""),
            (":", ""),
            ("@", ""),
        ] {
            assert_eq!(
                hostname(authority.as_bytes()),
                host.as_bytes(),
                "{authority}"
            );
        }
        let url = |u: &str| url_host(&Url::parse(u).unwrap());
        assert_eq!(url("https://LLM.example.com:8443"), "llm.example.com");
        assert_eq!(url("https://[2001:db8::1]"), "[2001:db8::1]");
    }

    #[test]
    fn the_api_host_serves_the_model_api_and_nothing_else() {
        for open in [hosts(false), hosts(true)] {
            for host in [
                "llm.example.com",
                "LLM.Example.COM",
                "llm.example.com:443",
                "llm.example.com:9000",
                "llm.example.com.",
            ] {
                for path in ["/v1", "/v1/models", "/v1beta/models", "/v2/rerank"] {
                    assert_eq!(open.refuses(&request(path, &[host])), None, "{host}{path}");
                }
                for path in [
                    "/",
                    "/platform/v1/auth/methods",
                    "/mcp",
                    "/oauth/token",
                    "/ingest/v1/events",
                    "/.well-known/oauth-authorization-server",
                    "/healthz",
                    "/v1x",
                    "/v3/models",
                    "/V1/models",
                    "//v1/models",
                    "/v1%2F..%2Fplatform",
                ] {
                    assert_eq!(
                        open.refuses(&request(path, &[host])),
                        Some(Refused::NotTheModelApi),
                        "{host}{path}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_installs_own_host_loses_the_model_api_only_when_switched_off() {
        let model = request("/v1/models", &["Kaeso.example.com:443"]);
        assert_eq!(hosts(false).refuses(&model), None);
        assert_eq!(
            hosts(true).refuses(&model),
            Some(Refused::MovedToTheApiHost)
        );
        let platform = request("/platform/v1/auth/methods", &["kaeso.example.com"]);
        assert_eq!(hosts(true).refuses(&platform), None);
    }

    #[test]
    fn any_other_host_and_none_are_served_as_before() {
        for named in [
            &["gateway:8080"][..],
            &["192.0.2.7"],
            &["llm.example.com.example.net"],
            &["xllm.example.com"],
            &[""],
            &[],
        ] {
            for path in ["/v1/models", "/platform/v1/auth/methods", "/healthz"] {
                assert_eq!(
                    hosts(true).refuses(&request(path, named)),
                    None,
                    "{named:?}"
                );
            }
        }
    }

    #[test]
    fn a_request_naming_two_hosts_is_held_to_both() {
        let platform = "/platform/v1/auth/methods";
        for req in [
            request(platform, &[PUBLIC, API]),
            request(platform, &[API, PUBLIC]),
            request(&format!("https://{API}{platform}"), &[PUBLIC]),
            request(&format!("https://{PUBLIC}{platform}"), &[API]),
            request(&format!("https://{API}{platform}"), &[]),
        ] {
            assert_eq!(hosts(true).refuses(&req), Some(Refused::NotTheModelApi));
        }
        for req in [
            request("/v1/models", &[API, PUBLIC]),
            request(&format!("https://{API}/v1/models"), &[PUBLIC]),
        ] {
            assert_eq!(hosts(true).refuses(&req), Some(Refused::MovedToTheApiHost));
        }
    }
}
