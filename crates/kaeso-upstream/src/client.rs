use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use hyper::body::{Frame, Incoming, SizeHint};
use hyper::header::{AUTHORIZATION, HeaderName, HeaderValue};
use hyper::{HeaderMap, Method, Request, Response};
use hyper_util::client::proxy::matcher::Matcher;
use url::Url;

use crate::Outgoing;
use crate::direct::Direct;

pub(crate) type BoxError = Box<dyn std::error::Error + Send + Sync>;

// Room for a call's headers without growing: an SDK sends up to twenty.
const HEADERS: usize = 24;

pub(crate) fn put(
    headers: &mut HeaderMap,
    name: &str,
    value: &str,
    secret: bool,
) -> Result<(), BoxError> {
    let mut value = HeaderValue::from_str(value)?;
    value.set_sensitive(secret);
    headers.try_append(HeaderName::from_bytes(name.as_bytes())?, value)?;
    Ok(())
}

// A user and a password in a base URL are sent as Basic authentication, not as part of the address.
fn sign_in(url: &mut Url) -> Result<Option<HeaderValue>, BoxError> {
    use base64::Engine as _;
    if url.username().is_empty() && url.password().is_none() {
        return Ok(None);
    }
    let decoded = |s: &str| percent_encoding::percent_decode_str(s).collect::<Vec<u8>>();
    let mut pair = decoded(url.username());
    pair.push(b':');
    pair.extend(decoded(url.password().unwrap_or_default()));
    let encoded = base64::engine::general_purpose::STANDARD.encode(pair);
    let mut value = HeaderValue::from_str(&format!("Basic {encoded}"))?;
    value.set_sensitive(true);
    url.set_username("").map_err(|()| NotHttp)?;
    url.set_password(None).map_err(|()| NotHttp)?;
    Ok(Some(value))
}

#[derive(Debug, thiserror::Error)]
#[error("the provider's address is not an http or https URL")]
pub(crate) struct NotHttp;

pub(crate) fn request(
    method: Method,
    mut url: Url,
    call: Outgoing,
    private: &[&str],
    secrets: impl Iterator<Item = (&'static str, String)>,
) -> Result<Request<Bytes>, BoxError> {
    if !url.has_host() || !matches!(url.scheme(), "http" | "https") {
        return Err(NotHttp.into());
    }
    let mut headers = HeaderMap::with_capacity(HEADERS);
    if let Some(basic) = sign_in(&mut url)? {
        headers.insert(AUTHORIZATION, basic);
    }
    for (name, value) in call.headers.iter() {
        put(&mut headers, name, value, private.contains(&name))?;
    }
    for (name, value) in secrets {
        put(&mut headers, name, &value, true)?;
    }
    let mut request = Request::new(call.body);
    *request.method_mut() = method;
    *request.uri_mut() = url.as_str().parse()?;
    *request.headers_mut() = headers;
    Ok(request)
}

#[derive(Clone, Debug)]
pub(crate) enum Client {
    Direct(Arc<Direct>),
    // A proxy stands before the provider; reqwest knows the tunnels and the passwords they ask for.
    Proxied(reqwest::Client),
}

impl Client {
    pub(crate) async fn send(&self, request: Request<Bytes>) -> Result<Response<Body>, BoxError> {
        match self {
            Client::Direct(client) => Ok(client.send(request).await?.map(Body::Direct)),
            Client::Proxied(client) => {
                let answer = client.execute(request.try_into()?).await;
                Ok(answered(answer.map_err(reqwest::Error::without_url)?))
            }
        }
    }
}

// Whether the environment names a proxy for calls to `base`, read the way reqwest reads it.
pub(crate) fn proxied(base: &Url) -> bool {
    base.as_str()
        .parse()
        .is_ok_and(|base| Matcher::from_system().intercept(&base).is_some())
}

pub(crate) fn answered(answer: reqwest::Response) -> Response<Body> {
    Response::<reqwest::Body>::from(answer).map(Body::Proxied)
}

#[derive(Debug)]
pub(crate) enum Body {
    Direct(Incoming),
    Proxied(reqwest::Body),
}

impl hyper::body::Body for Body {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        match self.get_mut() {
            Body::Direct(body) => Pin::new(body).poll_frame(cx).map_err(Into::into),
            Body::Proxied(body) => Pin::new(body).poll_frame(cx).map_err(Into::into),
        }
    }

    fn is_end_stream(&self) -> bool {
        match self {
            Body::Direct(body) => body.is_end_stream(),
            Body::Proxied(body) => body.is_end_stream(),
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Body::Direct(body) => body.size_hint(),
            Body::Proxied(body) => body.size_hint(),
        }
    }
}
