use std::convert::Infallible;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Empty, Full, Limited};
use hyper::body::Incoming;
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::http::request::Parts;
use hyper::{Method, Request, Response, StatusCode, Uri};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::{UnixListener, UnixStream};

use crate::guard::{self, Refused};

pub const LISTEN: &str = "/run/docker-filter/docker.sock";
pub const DOCKER: &str = "/var/run/docker.sock";
const MAX_JSON: usize = 1 << 20;
const MAX_INSPECT: usize = 16 << 20;

type Body = BoxBody<Bytes, hyper::Error>;

#[derive(Debug, thiserror::Error)]
pub enum FilterError {
    #[error("KAESO_DIR must be the install's folder; set KAESO_DIR in .env")]
    NoDir,
    #[error("cannot listen on {0}: {1}")]
    Listen(String, std::io::Error),
}

enum Stop {
    Refused(Refused),
    Missing(String),
    Docker,
}

impl From<Refused> for Stop {
    fn from(why: Refused) -> Stop {
        Stop::Refused(why)
    }
}

enum Call {
    Read,
    Container(String),
    Rename(String),
    Start(String),
    Create,
    Network,
    Volume,
    Pull,
    Tag(String),
    Archive(String),
}

const HOP_BY_HOP: [HeaderName; 7] = [
    header::CONNECTION,
    HeaderName::from_static("keep-alive"),
    HeaderName::from_static("proxy-connection"),
    header::TRANSFER_ENCODING,
    header::TE,
    header::TRAILER,
    header::UPGRADE,
];

fn unversioned(path: &str) -> &str {
    let rest = path.trim_start_matches('/');
    let (first, after) = rest.split_once('/').unwrap_or((rest, ""));
    let version = first
        .strip_prefix('v')
        .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'));
    if version { after } else { rest }
}

fn is_id(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn route(method: &Method, path: &str) -> Option<Call> {
    let parts: Vec<&str> = unversioned(path).split('/').collect();
    let call = match (method.as_str(), parts.as_slice()) {
        ("GET" | "HEAD", ["_ping"]) => Call::Read,
        ("GET", ["version" | "networks" | "volumes"] | ["containers", "json"]) => Call::Read,
        ("GET", ["containers", id, "json" | "logs"]) if is_id(id) => {
            Call::Container((*id).to_owned())
        }
        ("GET", ["networks" | "volumes", name]) if is_id(name) => Call::Read,
        ("GET", ["images", name @ .., "json"]) if !name.is_empty() => Call::Read,
        ("POST", ["containers", "create"]) => Call::Create,
        ("POST", ["containers", id, "start"]) if is_id(id) => Call::Start((*id).to_owned()),
        ("POST", ["containers", id, "stop"]) if is_id(id) => Call::Container((*id).to_owned()),
        ("POST", ["containers", id, "rename"]) if is_id(id) => Call::Rename((*id).to_owned()),
        ("DELETE", ["containers", id]) if is_id(id) => Call::Container((*id).to_owned()),
        ("POST", ["images", "create"]) => Call::Pull,
        ("POST", ["images", name @ .., "tag"]) if !name.is_empty() => Call::Tag(name.join("/")),
        ("POST", ["networks", "create"]) => Call::Network,
        ("POST", ["volumes", "create"]) => Call::Volume,
        ("PUT", ["containers", id, "archive"]) if is_id(id) => Call::Archive((*id).to_owned()),
        _ => return None,
    };
    Some(call)
}

fn boxed<B>(body: B) -> Body
where
    B: hyper::body::Body<Data = Bytes, Error = Infallible> + Send + Sync + 'static,
{
    body.map_err(|never| match never {}).boxed()
}

fn answer(status: StatusCode, message: &str) -> Response<Body> {
    let text = serde_json::to_vec(&json!({ "message": message })).unwrap_or_default();
    let mut response = Response::new(boxed(Full::new(Bytes::from(text))));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response
}

fn without_hops(headers: &mut HeaderMap) {
    for name in &HOP_BY_HOP {
        headers.remove(name);
    }
}

fn first(query: &str, name: &str) -> Option<String> {
    url::form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

async fn json_body(body: Incoming) -> Result<Value, Refused> {
    let bytes = Limited::new(body, MAX_JSON)
        .collect()
        .await
        .map_err(|_| Refused::Body)?
        .to_bytes();
    guard::plain(&bytes)
}

async fn no_body(body: Incoming, call: &str) -> Result<(), Refused> {
    match Limited::new(body, 0).collect().await {
        Ok(_) => Ok(()),
        Err(_) => Err(Refused::Call(format!("{call} with a body"))),
    }
}

fn json(value: &Value) -> Body {
    boxed(Full::new(Bytes::from(
        serde_json::to_vec(value).unwrap_or_default(),
    )))
}

// The Compose project the filter belongs to, and the volume it shares its socket through.
#[derive(Clone, Debug)]
pub struct Install {
    pub project: String,
    pub own_volume: Option<String>,
}

// Whether a container joins its networks now, by a create, or joined them already.
#[derive(Clone, Copy)]
enum Joining<'a> {
    New(Option<&'a str>),
    Already,
}

pub struct Filter {
    docker: PathBuf,
    dir: String,
    subnets: Vec<String>,
    listen_on: PathBuf,
    install: tokio::sync::Mutex<Option<Install>>,
    starting: tokio::sync::Mutex<()>,
}

// The call goes to the container the checks inspected, not to a name that a rename between the
// check and the call could move to another one.
fn to_container(parts: &mut Parts, named: &str, id: &str) -> Result<(), Stop> {
    let path = parts.uri.path();
    let from = format!("/containers/{named}");
    let at = path.find(&from).ok_or(Stop::Docker)?;
    let rest = &path[at + from.len()..];
    if !(rest.is_empty() || rest.starts_with('/')) {
        return Err(Stop::Docker);
    }
    let mut rewritten = format!("{}/containers/{id}{rest}", &path[..at]);
    if let Some(query) = parts.uri.query() {
        rewritten = format!("{rewritten}?{query}");
    }
    parts.uri = Uri::try_from(rewritten).map_err(|_| Stop::Docker)?;
    Ok(())
}

impl Filter {
    pub fn new(docker: impl Into<PathBuf>, dir: Option<&str>) -> Result<Filter, FilterError> {
        let dir = dir
            .filter(|d| d.starts_with('/'))
            .map(guard::clean)
            .filter(|d| d != "/")
            .ok_or(FilterError::NoDir)?;
        Ok(Filter {
            docker: docker.into(),
            dir,
            subnets: Vec::new(),
            listen_on: PathBuf::from(LISTEN),
            install: tokio::sync::Mutex::new(None),
            starting: tokio::sync::Mutex::new(()),
        })
    }

    #[must_use]
    pub fn with_install(self, install: Install) -> Filter {
        Filter {
            install: tokio::sync::Mutex::new(Some(install)),
            ..self
        }
    }

    // The subnets a new network may choose: the edge network's, from `EDGE_SUBNET`.
    #[must_use]
    pub fn with_subnets(self, subnets: &[&str]) -> Filter {
        Filter {
            subnets: subnets
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
            ..self
        }
    }

    #[must_use]
    fn listening_on(self, path: &Path) -> Filter {
        Filter {
            listen_on: path.to_owned(),
            ..self
        }
    }

    async fn send(&self, request: Request<Body>) -> Result<Response<Incoming>, Stop> {
        let stream = UnixStream::connect(&self.docker)
            .await
            .map_err(|_| Stop::Docker)?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(|_| Stop::Docker)?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        sender.send_request(request).await.map_err(|_| Stop::Docker)
    }

    async fn forward(&self, parts: Parts, body: Body, json: bool) -> Result<Response<Body>, Stop> {
        let mut request = Request::new(body);
        *request.method_mut() = parts.method;
        if let Some(path) = parts.uri.path_and_query() {
            *request.uri_mut() = Uri::from(path.clone());
        }
        let headers = request.headers_mut();
        *headers = parts.headers;
        without_hops(headers);
        headers.remove(header::CONTENT_LENGTH);
        headers.insert(header::HOST, HeaderValue::from_static("docker"));
        if json {
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
        }
        let (mut head, streamed) = self.send(request).await?.into_parts();
        without_hops(&mut head.headers);
        Ok(Response::from_parts(head, streamed.boxed()))
    }

    async fn inspect(&self, id: &str) -> Result<Value, Stop> {
        self.read(&format!("/containers/{id}/json"))
            .await?
            .ok_or_else(|| Stop::Missing(id.to_owned()))
    }

    // The volumes and networks a container uses, as Docker knows them now.
    async fn reaches(&self, spec: &Value, joining: Joining<'_>) -> Result<(), Stop> {
        let install = self.install().await?;
        let own = install.own_volume.as_deref();
        let named = |kind: &str, name: &str| {
            format!(
                "/{kind}/{}",
                url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>()
            )
        };
        for name in guard::named_volumes(spec) {
            guard::named_volume(&name, own, &install.project, None)?;
            let inspected = self.read(&named("volumes", &name)).await?;
            guard::named_volume(&name, own, &install.project, inspected.as_ref())?;
        }
        for name in guard::networks(spec)? {
            let Some(network) = self.read(&named("networks", &name)).await? else {
                continue;
            };
            if guard::of_project(&network, &install.project) {
                continue;
            }
            let Joining::New(container) = joining else {
                continue;
            };
            let id = network
                .get("Id")
                .and_then(Value::as_str)
                .filter(|i| is_id(i))
                .ok_or(Stop::Docker)?;
            let held = self.held_on(&install.project, id).await?;
            let endpoint = spec
                .get("NetworkingConfig")
                .and_then(|n| n.get("EndpointsConfig"))
                .and_then(|e| e.get(&name));
            guard::shared(&name, endpoint, container, &install.project, &held)?;
        }
        Ok(())
    }

    // What the install's containers have on a network: their endpoints there.
    async fn held_on(&self, project: &str, network: &str) -> Result<Vec<Value>, Stop> {
        let filters = json!({ "label": [format!("com.docker.compose.project={project}")] });
        let path = format!(
            "/containers/json?all=1&filters={}",
            url::form_urlencoded::byte_serialize(filters.to_string().as_bytes())
                .collect::<String>()
        );
        let listed = self.read(&path).await?.unwrap_or(Value::Null);
        let mut held = Vec::new();
        for id in listed
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c.get("Id").and_then(Value::as_str))
            .filter(|i| is_id(i))
        {
            let Some(container) = self.read(&format!("/containers/{id}/json")).await? else {
                continue;
            };
            if guard::owner(&container, project) != guard::Owner::Install {
                continue;
            }
            held.extend(
                container
                    .get("NetworkSettings")
                    .and_then(|n| n.get("Networks"))
                    .and_then(Value::as_object)
                    .into_iter()
                    .flat_map(|networks| networks.values())
                    .filter(|e| e.get("NetworkID").and_then(Value::as_str) == Some(network))
                    .cloned(),
            );
        }
        Ok(held)
    }

    // A call acts on one of the install's containers only, never on another stack's: their
    // settings hold that stack's secrets, and stopping or removing them takes it down.
    async fn own_container(&self, id: &str) -> Result<(Value, String), Stop> {
        let container = self.inspect(id).await?;
        let install = self.install().await?;
        let own = match guard::owner(&container, &install.project) {
            guard::Owner::Install => true,
            guard::Owner::RunnerOn(network) => self
                .read(&format!(
                    "/networks/{}",
                    url::form_urlencoded::byte_serialize(network.as_bytes()).collect::<String>()
                ))
                .await?
                .is_some_and(|n| guard::of_project(&n, &install.project)),
            guard::Owner::Other => false,
        };
        if !own {
            return Err(Refused::Foreign(id.to_owned()).into());
        }
        let real = container
            .get("Id")
            .and_then(Value::as_str)
            .filter(|i| is_id(i))
            .ok_or(Stop::Docker)?
            .to_owned();
        Ok((container, real))
    }

    // A container that joins a network it shares with other stacks keeps a name of the install's.
    async fn renamed(&self, container: &Value, to: &str) -> Result<(), Stop> {
        let install = self.install().await?;
        let networks: Vec<String> = container
            .get("NetworkSettings")
            .and_then(|n| n.get("Networks"))
            .and_then(Value::as_object)
            .map(|n| n.keys().cloned().collect())
            .unwrap_or_default();
        for name in networks {
            let path = format!(
                "/networks/{}",
                url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>()
            );
            let shared = self
                .read(&path)
                .await?
                .is_some_and(|n| !guard::of_project(&n, &install.project));
            if shared && !guard::install_name(to, &install.project) {
                return Err(Refused::Shared(name).into());
            }
        }
        Ok(())
    }

    // Read from the filter's own container the first time a call needs it: Docker names a
    // container's host after its id, and only a container that mounts the socket folder is
    // trusted to be this one.
    async fn install(&self) -> Result<Install, Stop> {
        let mut known = self.install.lock().await;
        if let Some(install) = known.as_ref() {
            return Ok(install.clone());
        }
        let host = std::env::var("HOSTNAME")
            .ok()
            .filter(|h| is_id(h))
            .ok_or(Refused::Unknown)?;
        let me = self
            .read(&format!("/containers/{host}/json"))
            .await?
            .ok_or(Refused::Unknown)?;
        let project = me
            .get("Config")
            .and_then(|c| c.get("Labels"))
            .and_then(|l| l.get("com.docker.compose.project"))
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
            .ok_or(Refused::Unknown)?
            .to_owned();
        let folder = self.listen_on.parent().and_then(Path::to_str);
        let own_volume = me
            .get("Mounts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|m| folder.is_some() && m.get("Destination").and_then(Value::as_str) == folder)
            .and_then(|m| m.get("Name"))
            .and_then(Value::as_str)
            .ok_or(Refused::Unknown)?
            .to_owned();
        let install = Install {
            project,
            own_volume: Some(own_volume),
        };
        *known = Some(install.clone());
        Ok(install)
    }

    // The container a start or a copy acts on, once it is one the filter could have created.
    async fn checked_container(&self, id: &str) -> Result<(Value, String), Stop> {
        let (container, real) = self.own_container(id).await?;
        guard::created(&container, &self.dir)?;
        let endpoints = container
            .get("NetworkSettings")
            .and_then(|n| n.get("Networks"))
            .cloned()
            .unwrap_or(Value::Null);
        self.reaches(
            &json!({
                "HostConfig": container.get("HostConfig"),
                "NetworkingConfig": { "EndpointsConfig": endpoints },
            }),
            Joining::Already,
        )
        .await?;
        Ok((container, real))
    }

    async fn read(&self, path: &str) -> Result<Option<Value>, Stop> {
        let mut request = Request::new(boxed(Empty::new()));
        *request.uri_mut() = Uri::try_from(path).map_err(|_| Stop::Docker)?;
        request
            .headers_mut()
            .insert(header::HOST, HeaderValue::from_static("docker"));
        let response = self.send(request).await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(Stop::Docker);
        }
        let bytes = Limited::new(response.into_body(), MAX_INSPECT)
            .collect()
            .await
            .map_err(|_| Stop::Docker)?
            .to_bytes();
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| Stop::Docker)
    }

    async fn checked(&self, request: Request<Incoming>) -> Result<Response<Body>, Stop> {
        let (mut parts, body) = request.into_parts();
        let call = format!("{} {}", parts.method, parts.uri.path());
        if parts.headers.contains_key(header::UPGRADE) {
            return Err(Refused::Call(format!("{call} with an upgrade")).into());
        }
        let route = route(&parts.method, parts.uri.path()).ok_or(Refused::Call(call.clone()))?;
        let query = parts.uri.query().unwrap_or_default().to_owned();
        match route {
            Call::Read => {
                no_body(body, &call).await?;
                self.forward(parts, boxed(Empty::new()), false).await
            }
            Call::Container(id) => {
                no_body(body, &call).await?;
                let (_, real) = self.own_container(&id).await?;
                to_container(&mut parts, &id, &real)?;
                self.forward(parts, boxed(Empty::new()), false).await
            }
            Call::Rename(id) => {
                no_body(body, &call).await?;
                let (container, real) = self.own_container(&id).await?;
                self.renamed(&container, &first(&query, "name").unwrap_or_default())
                    .await?;
                to_container(&mut parts, &id, &real)?;
                self.forward(parts, boxed(Empty::new()), false).await
            }
            Call::Start(id) => {
                no_body(body, &call).await?;
                let _turn = self.starting.lock().await;
                let (_, real) = self.checked_container(&id).await?;
                to_container(&mut parts, &id, &real)?;
                self.forward(parts, boxed(Empty::new()), false).await
            }
            Call::Pull => {
                no_body(body, &call).await?;
                guard::pull(&query)?;
                self.forward(parts, boxed(Empty::new()), false).await
            }
            Call::Create => {
                let mut spec = json_body(body).await?;
                let name = first(&query, "name");
                guard::create(&mut spec, name.as_deref(), &self.dir)?;
                self.reaches(&spec, Joining::New(name.as_deref())).await?;
                self.forward(parts, json(&spec), true).await
            }
            Call::Tag(source) => {
                no_body(body, &call).await?;
                guard::tag(&source, &query)?;
                self.forward(parts, boxed(Empty::new()), false).await
            }
            Call::Network => {
                let spec = json_body(body).await?;
                guard::network(&spec, &self.subnets)?;
                self.forward(parts, json(&spec), true).await
            }
            Call::Volume => {
                let spec = json_body(body).await?;
                guard::volume(&spec)?;
                self.forward(parts, json(&spec), true).await
            }
            // Starts wait for this turn too, so the container can't start between the check
            // and the copy.
            Call::Archive(id) => {
                let _turn = self.starting.lock().await;
                let (container, real) = self.checked_container(&id).await?;
                guard::copy_into(&container)?;
                to_container(&mut parts, &id, &real)?;
                self.forward(parts, body.boxed(), false).await
            }
        }
    }

    async fn handle(
        self: Arc<Self>,
        request: Request<Incoming>,
    ) -> Result<Response<Body>, Infallible> {
        let call = format!("{} {}", request.method(), request.uri().path());
        Ok(match self.checked(request).await {
            Ok(response) => response,
            Err(Stop::Refused(why)) => {
                tracing::warn!(call = %call, why = %why, "the Docker filter refused a call");
                answer(
                    StatusCode::FORBIDDEN,
                    &format!("the Docker filter refuses this call: {why}"),
                )
            }
            Err(Stop::Missing(id)) => {
                answer(StatusCode::NOT_FOUND, &format!("No such container: {id}"))
            }
            Err(Stop::Docker) => answer(
                StatusCode::BAD_GATEWAY,
                "the Docker filter cannot reach Docker",
            ),
        })
    }

    pub async fn serve(
        self: Arc<Self>,
        listener: UnixListener,
        shutdown: impl Future<Output = ()>,
    ) {
        tokio::pin!(shutdown);
        loop {
            let stream = tokio::select! {
                () = &mut shutdown => return,
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => stream,
                    Err(e) => {
                        tracing::warn!(error = %e, "the Docker filter cannot accept a connection");
                        continue;
                    }
                },
            };
            let filter = Arc::clone(&self);
            tokio::spawn(async move {
                let service =
                    hyper::service::service_fn(move |request| Arc::clone(&filter).handle(request));
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    }
}

pub fn listen(path: &Path) -> Result<UnixListener, FilterError> {
    let failed = |e| FilterError::Listen(path.display().to_string(), e);
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(failed(e)),
    }
    let listener = UnixListener::bind(path).map_err(failed)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(failed)?;
    Ok(listener)
}

pub async fn healthy(path: &Path) -> bool {
    let ping = async {
        let stream = UnixStream::connect(path).await.ok()?;
        let (mut sender, connection) =
            hyper::client::conn::http1::handshake::<_, Empty<Bytes>>(TokioIo::new(stream))
                .await
                .ok()?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let mut request = Request::new(Empty::new());
        *request.uri_mut() = Uri::from_static("/_ping");
        request
            .headers_mut()
            .insert(header::HOST, HeaderValue::from_static("docker"));
        let response = sender.send_request(request).await.ok()?;
        Some(response.status().is_success())
    };
    tokio::time::timeout(Duration::from_secs(3), ping)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}

pub async fn run(
    listen_on: &Path,
    docker: &Path,
    dir: Option<&str>,
    subnets: &[&str],
    shutdown: impl Future<Output = ()>,
) -> Result<(), FilterError> {
    let filter = Arc::new(
        Filter::new(docker, dir)?
            .with_subnets(subnets)
            .listening_on(listen_on),
    );
    if let Err(Stop::Refused(why)) = filter.install().await {
        tracing::warn!(why = %why, "the Docker filter refuses containers until it can read its own");
    }
    let listener = listen(listen_on)?;
    tracing::info!(
        listen = %listen_on.display(),
        dir = %filter.dir,
        subnets = ?filter.subnets,
        "the Docker filter listens"
    );
    filter.serve(listener, shutdown).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_are_routed_with_and_without_an_api_version() {
        let post = Method::POST;
        assert!(matches!(
            route(&post, "/v1.44/containers/create"),
            Some(Call::Create)
        ));
        assert!(matches!(
            route(&post, "/containers/create"),
            Some(Call::Create)
        ));
        assert!(matches!(
            route(&Method::PUT, &format!("/v1.54/containers/{}/archive", "a".repeat(64))),
            Some(Call::Archive(id)) if id == "a".repeat(64)
        ));
        assert!(matches!(
            route(
                &post,
                "/v1.44/images/ghcr.io/logicplanes/kaeso-gateway@sha256:aa/tag"
            ),
            Some(Call::Tag(source)) if source == "ghcr.io/logicplanes/kaeso-gateway@sha256:aa"
        ));
        assert!(route(&post, "/v1.44/images/tag").is_none());
        for refused in [
            "/v1.44/containers/abc/exec",
            "/v1.44/containers/abc/attach",
            "/v1.44/containers/abc/kill",
            "/v1.44/containers/abc/update",
            "/v1.44/containers%2Fcreate",
            "/v1.44/containers/../create",
            "/v1.44/build",
            "/v1.44/images/load",
            "/v1.44/plugins/pull",
            "/v1.44/services/create",
        ] {
            assert!(route(&post, refused).is_none(), "{refused}");
        }
        assert!(route(&Method::DELETE, "/v1.44/images/abc").is_none());
        assert!(route(&Method::PUT, "/v1.44/containers/../archive").is_none());
    }

    #[test]
    fn the_filter_needs_the_install_folder() {
        for dir in [
            None,
            Some(""),
            Some("/"),
            Some("srv/kaeso"),
            Some("/.."),
            Some("//"),
        ] {
            assert!(
                matches!(Filter::new(DOCKER, dir), Err(FilterError::NoDir)),
                "{dir:?}"
            );
        }
        assert_eq!(
            Filter::new(DOCKER, Some("/srv/kaeso/")).map(|f| f.dir).ok(),
            Some("/srv/kaeso".into())
        );
    }
}
