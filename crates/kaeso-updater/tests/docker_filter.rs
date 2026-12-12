#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use kaeso_updater::docker_filter::{self, Filter, Install};
use kaeso_updater::runner::{self, Place, Task};
use serde_json::{Value, json};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

const DIR: &str = "/srv/kaeso";
const HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const STOPPED: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const RUNNING: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
// A stopped container of another stack on the same host, which binds the host's root.
const FOREIGN: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
// A stopped container that mounts the volume holding the filter's own socket.
const BEHIND: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
// A container Docker no longer has.
const GONE: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
// The install's console, which also joins a network made by hand that it shares with a proxy.
const HOLDER: &str = "1111111111111111111111111111111111111111111111111111111111111111";
// A compose runner of this install, and one of another install on the same host.
const RUNNER: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const STRAY: &str = "3333333333333333333333333333333333333333333333333333333333333333";
const PROXY_ADDRESS: &str = "198.51.100.7";
const EDGE_SUBNET: &str = "192.0.2.0/24";

type Body = BoxBody<Bytes, Infallible>;
type Chunk = Result<Frame<Bytes>, Infallible>;
type Chunks = mpsc::UnboundedSender<Chunk>;

#[derive(Clone, Debug)]
struct Seen {
    method: Method,
    path: String,
    content_type: Option<String>,
    body: Bytes,
}

#[derive(Clone, Default)]
struct Docker {
    seen: Arc<Mutex<Vec<Seen>>>,
    logs: Arc<Mutex<Option<mpsc::UnboundedReceiver<Chunk>>>>,
}

fn full(bytes: impl Into<Bytes>) -> Body {
    Full::new(bytes.into()).boxed()
}

fn digest(c: char) -> String {
    format!("sha256:{}", c.to_string().repeat(64))
}

impl Docker {
    async fn answer(self, request: Request<Incoming>) -> Result<Response<Body>, Infallible> {
        let (parts, body) = request.into_parts();
        let path = parts.uri.path().to_owned();
        let body = body
            .collect()
            .await
            .map(|b| b.to_bytes())
            .unwrap_or_default();
        if path == "/_ping" {
            return Ok(Response::new(full("OK")));
        }
        let missing = || {
            let mut missing = Response::new(full(r#"{"message":"no such object"}"#));
            *missing.status_mut() = StatusCode::NOT_FOUND;
            Ok(missing)
        };
        let query = parts.uri.query().unwrap_or_default();
        if path == "/containers/json" && query.contains("com.docker.compose.project%3Dkaeso") {
            // Docker's label filter is trusted to narrow the list, not to be right about it.
            let listed = json!([{ "Id": HOLDER }, { "Id": STOPPED }, { "Id": FOREIGN }]);
            return Ok(Response::new(full(listed.to_string())));
        }
        let inspected = path
            .strip_prefix("/containers/")
            .and_then(|p| p.strip_suffix("/json"));
        if let Some(id) = inspected {
            if id == GONE {
                return missing();
            }
            return Ok(Response::new(full(inspect(id).to_string())));
        }
        if let Some(name) = path.strip_prefix("/volumes/") {
            let (project, options) = match name {
                "kaeso_postgres"
                | "kaeso_caddy_data"
                | "kaeso_maintenance"
                | "kaeso_updater"
                | "kaeso_docker_filter" => ("kaeso", Value::Null),
                "kaeso_host_root" => (
                    "kaeso",
                    json!({ "type": "none", "o": "bind", "device": "/" }),
                ),
                "portainer_data" => ("portainer", Value::Null),
                _ => return missing(),
            };
            let labels = json!({ "com.docker.compose.project": project });
            return Ok(Response::new(full(
                json!({ "Name": name, "Driver": "local", "Options": options, "Labels": labels })
                    .to_string(),
            )));
        }
        if let Some(name) = path.strip_prefix("/networks/") {
            let labels = match name {
                "kaeso_edge" | "kaeso_data" | "kaeso_docker" | "kaeso_updates" => {
                    json!({ "com.docker.compose.project": "kaeso" })
                }
                "traefik_internal" => json!({ "com.docker.compose.project": "traefik" }),
                "other_docker" => json!({ "com.docker.compose.project": "other" }),
                "kaeso-proxy" | "lan" => Value::Null,
                _ => return missing(),
            };
            let network = json!({ "Name": name, "Id": format!("{name}-id"), "Driver": "bridge", "Labels": labels });
            return Ok(Response::new(full(network.to_string())));
        }
        self.seen.lock().unwrap().push(Seen {
            method: parts.method.clone(),
            path: parts
                .uri
                .path_and_query()
                .map(|p| p.to_string())
                .unwrap_or_default(),
            content_type: parts
                .headers
                .get(hyper::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
            body,
        });
        if path.ends_with("/logs") {
            let chunks = self.logs.lock().unwrap().take().unwrap();
            let stream = futures::stream::unfold(chunks, |mut rx| async move {
                rx.recv().await.map(|c| (c, rx))
            });
            return Ok(Response::new(StreamBody::new(stream).boxed()));
        }
        let mut response = Response::new(full(format!(r#"{{"Id":"{HEX}"}}"#)));
        if path.ends_with("/containers/create") {
            *response.status_mut() = StatusCode::CREATED;
        }
        Ok(response)
    }
}

// What Docker's inspect returns: a gateway Compose created, under its id or its name, unless the id
// is one of the containers above.
fn inspect(id: &str) -> Value {
    let id = if id == "kaeso-gateway-1" { STOPPED } else { id };
    let mut config = gateway_clone();
    let mut host = config["HostConfig"].take();
    if let Some(c) = config.as_object_mut() {
        c.remove("HostConfig");
        c.remove("NetworkingConfig");
    }
    config["Labels"]["com.docker.compose.project"] = json!("kaeso");
    let mut networks =
        json!({ "kaeso_edge": { "NetworkID": "kaeso_edge-id", "Aliases": ["gateway"] } });
    match id {
        FOREIGN => {
            config["Image"] = json!(format!("docker.io/library/traefik@{}", digest('f')));
            config["Labels"] = json!({ "com.docker.compose.project": "traefik" });
            host["Binds"] = json!(["/:/host"]);
            networks["kaeso-proxy"] =
                json!({ "NetworkID": "kaeso-proxy-id", "Aliases": ["nextcloud"] });
        }
        BEHIND => {
            host["Mounts"] = json!([volume("kaeso_docker_filter", "/run/docker-filter")]);
        }
        HOLDER => {
            networks["kaeso-proxy"] = json!({
                "NetworkID": "kaeso-proxy-id", "EndpointID": "e1",
                "Aliases": ["kaeso-console-1", "console", "kaeso-console"],
                "DNSNames": ["kaeso-console-1", "console", "kaeso-console", "111111111111"],
                "IPAMConfig": { "IPv4Address": PROXY_ADDRESS }, "IPAddress": PROXY_ADDRESS,
                "MacAddress": "02:42:c6:33:64:07", "DriverOpts": null, "Links": null
            });
        }
        RUNNER | STRAY => {
            config["Labels"] =
                json!({ "app.kaeso.updater.runner": "upd_1", "app.kaeso.updater.task": "up" });
            host["NetworkMode"] = json!(if id == RUNNER {
                "kaeso_docker"
            } else {
                "other_docker"
            });
            networks = json!({});
        }
        _ => {}
    }
    json!({
        "Id": id,
        "State": { "Running": id == RUNNING, "Restarting": false, "Paused": false },
        "Config": config,
        "HostConfig": host,
        "NetworkSettings": { "Networks": networks },
    })
}

struct World {
    dir: PathBuf,
    filter: PathBuf,
    docker: Docker,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn serve_unix(listener: UnixListener, docker: Docker) {
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let docker = docker.clone();
            tokio::spawn(async move {
                let service = hyper::service::service_fn(move |r| docker.clone().answer(r));
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    });
}

async fn world(name: &str) -> World {
    let dir = std::env::temp_dir().join(format!("kaeso-filter-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("docker.sock");
    let docker = Docker::default();
    serve_unix(UnixListener::bind(&socket).unwrap(), docker.clone());
    let filter = dir.join("filter.sock");
    let checked = Arc::new(
        Filter::new(&socket, Some(DIR))
            .unwrap()
            .with_subnets(&[EDGE_SUBNET])
            .with_install(Install {
                project: "kaeso".into(),
                own_volume: Some("kaeso_docker_filter".into()),
            }),
    );
    let listener = docker_filter::listen(&filter).unwrap();
    tokio::spawn(checked.serve(listener, std::future::pending()));
    World {
        dir,
        filter,
        docker,
    }
}

async fn send(socket: &Path, request: Request<Body>) -> Response<Incoming> {
    let stream = UnixStream::connect(socket).await.unwrap();
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(async move {
        let _ = connection.await;
    });
    sender.send_request(request).await.unwrap()
}

fn request(method: Method, path: &str, body: Body, json: bool) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "localhost");
    if json {
        builder = builder.header("content-type", "application/json");
    }
    builder.body(body).unwrap()
}

impl World {
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let json = body.is_some();
        let bytes = body.map(|b| b.to_string()).unwrap_or_default();
        let response = send(&self.filter, request(method, path, full(bytes), json)).await;
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    fn seen(&self) -> Vec<Seen> {
        std::mem::take(&mut *self.docker.seen.lock().unwrap())
    }
}

fn runner_spec() -> Value {
    let place = Place {
        image: format!("ghcr.io/logicplanes/kaeso-updater@{}", digest('a')),
        dir: DIR.into(),
        project: "kaeso".into(),
        network: "kaeso_docker".into(),
    };
    runner::spec(&place, Task::Up(Duration::from_secs(600)), "upd_1")
}

fn volume(source: &str, target: &str) -> Value {
    json!({ "Type": "volume", "Source": source, "Target": target, "VolumeOptions": {} })
}

fn compose_service(image: &str, host: Value) -> Value {
    json!({
        "Image": image,
        "Env": ["KAESO_DOMAIN=kaeso.example.com"],
        "Labels": { "com.docker.compose.project": "kaeso" },
        "HostConfig": host,
        "NetworkingConfig": { "EndpointsConfig": { "kaeso_edge": { "Aliases": ["kaeso-caddy-1", "caddy"] } } }
    })
}

fn console() -> String {
    format!("ghcr.io/logicplanes/kaeso-console:0.7.1@{}", digest('c'))
}

fn caddy() -> Value {
    compose_service(
        &console(),
        json!({
            "CapDrop": ["ALL"],
            "SecurityOpt": ["no-new-privileges:true"],
            "ReadonlyRootfs": true,
            "Tmpfs": { "/tmp": "" },
            "Sysctls": { "net.ipv4.ip_unprivileged_port_start": "0" },
            "PortBindings": { "443/tcp": [{ "HostIp": "", "HostPort": "443" }] },
            "Mounts": [volume("kaeso_caddy_data", "/data"), volume("kaeso_maintenance", "/srv/maintenance")],
            "NetworkMode": "kaeso_edge",
            "Memory": 536_870_912,
            "PidsLimit": 256,
            "RestartPolicy": { "Name": "unless-stopped" },
            "LogConfig": { "Type": "json-file", "Config": { "max-size": "10m" } }
        }),
    )
}

// What Docker's inspect returns for a gateway that Compose created, as the updater clones it.
const GATEWAY_HOST: &str = r#"{
            "Binds": null, "ContainerIDFile": "", "LogConfig": { "Type": "json-file", "Config": {} },
            "NetworkMode": "kaeso_edge", "PortBindings": {}, "RestartPolicy": { "Name": "unless-stopped", "MaximumRetryCount": 0 },
            "AutoRemove": false, "VolumeDriver": "", "VolumesFrom": null, "ConsoleSize": [0, 0], "CapAdd": null,
            "CapDrop": ["ALL"], "CgroupnsMode": "host", "Dns": null, "DnsOptions": null, "DnsSearch": null,
            "ExtraHosts": [], "GroupAdd": null, "IpcMode": "private", "Cgroup": "", "Links": null, "OomScoreAdj": 0,
            "PidMode": "", "Privileged": false, "PublishAllPorts": false, "ReadonlyRootfs": true,
            "SecurityOpt": ["no-new-privileges:true"], "UTSMode": "", "UsernsMode": "", "ShmSize": 67108864,
            "Runtime": "runc", "Isolation": "", "CpuShares": 0, "Memory": 2147483648, "NanoCpus": 0,
            "CgroupParent": "", "BlkioWeight": 0, "BlkioWeightDevice": null, "CpuPeriod": 0, "CpuQuota": 0,
            "CpusetCpus": "", "CpusetMems": "", "Devices": null, "DeviceCgroupRules": null, "DeviceRequests": null,
            "MemoryReservation": 0, "MemorySwap": 4294967296, "MemorySwappiness": null, "OomKillDisable": null,
            "PidsLimit": 1024, "Ulimits": [{ "Name": "nofile", "Hard": 65536, "Soft": 65536 }],
            "Mounts": [{ "Type": "bind", "Source": "/srv/kaeso/master-keys", "Target": "/run/secrets/master_keys", "ReadOnly": true }],
            "MaskedPaths": ["/proc/asound", "/proc/acpi", "/proc/kcore", "/proc/keys", "/proc/latency_stats", "/proc/timer_list",
                "/proc/timer_stats", "/proc/sched_debug", "/proc/scsi", "/sys/firmware", "/sys/devices/virtual/powercap"],
            "ReadonlyPaths": ["/proc/bus", "/proc/fs", "/proc/irq", "/proc/sys", "/proc/sysrq-trigger"],
            "Annotations": null
        }"#;

fn gateway_clone() -> Value {
    json!({
        "Hostname": "",
        "User": "nonroot:nonroot",
        "Env": ["KAESO_PUBLIC_URL=https://kaeso.example.com"],
        "Image": format!("ghcr.io/logicplanes/kaeso-gateway@{}", digest('d')),
        "Labels": { "com.docker.compose.service": "gateway" },
        "StopTimeout": 75,
        "HostConfig": serde_json::from_str::<Value>(GATEWAY_HOST).unwrap(),
        "NetworkingConfig": { "EndpointsConfig": { "kaeso_edge": { "Aliases": ["gateway"] } } }
    })
}

fn creates_that_pass() -> Vec<(&'static str, Value)> {
    let postgres = compose_service(
        &format!("postgres:18.6-alpine@{}", digest('e')),
        json!({ "CapDrop": ["ALL"], "CapAdd": ["CHOWN", "DAC_OVERRIDE", "FOWNER", "SETGID", "SETUID"],
                "Mounts": [volume("kaeso_postgres", "/var/lib/postgresql")], "NetworkMode": "kaeso_data" }),
    );
    let caddy_init = compose_service(
        &console(),
        json!({ "CapDrop": ["ALL"], "CapAdd": ["CAP_CHOWN", "CAP_DAC_OVERRIDE"], "NetworkMode": "none",
                "Mounts": [volume("kaeso_caddy_data", "/data")] }),
    );
    let updater = compose_service(
        &format!("ghcr.io/logicplanes/kaeso-updater:0.7.1@{}", digest('a')),
        json!({ "CapDrop": ["ALL"], "ReadonlyRootfs": true, "NetworkMode": "kaeso_updates",
                "Binds": ["/srv/kaeso/compose.yaml:/kaeso/compose.yaml:rw"],
                "Mounts": [volume("kaeso_maintenance", "/maintenance"), volume("kaeso_updater", "/state")] }),
    );
    vec![
        ("the compose runner", runner_spec()),
        ("a gateway cloned from its inspect", gateway_clone()),
        ("caddy", caddy()),
        ("postgres", postgres),
        ("caddy-init", caddy_init),
        ("the updater", updater),
    ]
}

#[tokio::test]
async fn every_container_an_update_creates_reaches_docker_as_it_was_sent() {
    let world = world("creates").await;
    for (what, spec) in creates_that_pass() {
        let (status, body) = world
            .call(
                Method::POST,
                "/v1.44/containers/create?name=kaeso-x-1",
                Some(spec.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{what}: {body}");
        let seen = world.seen();
        assert_eq!(seen.len(), 1, "{what}");
        assert_eq!(seen[0].path, "/v1.44/containers/create?name=kaeso-x-1");
        assert_eq!(seen[0].content_type.as_deref(), Some("application/json"));
        assert_eq!(
            serde_json::from_slice::<Value>(&seen[0].body).unwrap(),
            spec,
            "{what}"
        );
    }
}

#[tokio::test]
async fn the_other_calls_of_an_update_reach_docker() {
    let world = world("calls").await;
    let calls: Vec<(Method, String, Option<Value>)> = vec![
        (Method::GET, "/v1.44/version".into(), None),
        (Method::GET, "/v1.54/containers/json?all=1".into(), None),
        (Method::HEAD, "/_ping".into(), None),
        (
            Method::POST,
            format!(
                "/v1.44/images/create?fromImage=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag={}",
                digest('d')
            ),
            None,
        ),
        (
            Method::POST,
            format!(
                "/v1.54/images/create?fromImage=docker.io%2Flibrary%2Fpostgres&tag={}&platform=linux%2Famd64",
                digest('e')
            ),
            None,
        ),
        (
            Method::POST,
            format!(
                "/v1.54/images/create?fromImage=valkey%2Fvalkey%3A9.1.3-alpine%40{}",
                digest('f')
            ),
            None,
        ),
        (
            Method::POST,
            format!(
                "/v1.44/images/ghcr.io/logicplanes/kaeso-gateway@{}/tag?repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag=3.4.6",
                digest('d')
            ),
            None,
        ),
        (Method::POST, format!("/v1.54/containers/{HEX}/start"), None),
        (
            Method::POST,
            format!("/v1.54/containers/{HEX}/stop?t=15"),
            None,
        ),
        (
            Method::POST,
            format!("/v1.54/containers/{HEX}/rename?name=kaeso-gateway-1-previous"),
            None,
        ),
        (
            Method::DELETE,
            format!("/v1.44/containers/{HEX}?force=true"),
            None,
        ),
        // The bodies Docker Compose 5.6 sends for Kaeso's edge and data networks.
        (
            Method::POST,
            "/v1.54/networks/create".into(),
            Some(json!({
                "Name": "kaeso_edge", "Driver": "", "Scope": "",
                "IPAM": { "Driver": "", "Options": null, "Config": [{ "Subnet": EDGE_SUBNET }] },
                "Internal": false, "Attachable": false, "Ingress": false, "ConfigOnly": false,
                "ConfigFrom": null, "Options": null,
                "Labels": { "com.docker.compose.network": "edge", "com.docker.compose.project": "kaeso" }
            })),
        ),
        (
            Method::POST,
            "/v1.54/networks/create".into(),
            Some(json!({
                "Name": "kaeso_data", "Driver": "", "Scope": "", "IPAM": null,
                "Internal": true, "Attachable": false, "Ingress": false, "ConfigOnly": false,
                "ConfigFrom": null, "Options": null,
                "Labels": { "com.docker.compose.network": "data", "com.docker.compose.project": "kaeso" }
            })),
        ),
        (
            Method::POST,
            "/v1.54/volumes/create".into(),
            Some(json!({ "Name": "kaeso_postgres", "Driver": "local", "Labels": {} })),
        ),
    ];
    for (method, path, body) in calls {
        let (status, answer) = world.call(method.clone(), &path, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {answer}");
    }
    let seen: Vec<String> = world
        .seen()
        .iter()
        .map(|s| format!("{} {}", s.method, s.path))
        .collect();
    assert_eq!(seen.len(), 13, "{seen:?}");
}

#[tokio::test]
async fn each_container_setting_beyond_kaeso_s_services_is_refused_before_docker_sees_it() {
    let world = world("refused").await;
    let wider: Vec<(&str, Value)> = vec![
        ("/HostConfig/Privileged", json!(true)),
        ("/HostConfig/CapAdd", json!(["SYS_ADMIN"])),
        ("/HostConfig/CapAdd", json!(["cap_sys_ptrace"])),
        ("/HostConfig/CapAdd", json!(["ALL"])),
        ("/HostConfig/CapAdd", json!(["DAC_READ_SEARCH"])),
        ("/HostConfig/PidMode", json!("host")),
        (
            "/HostConfig/PidMode",
            json!("container:kaeso-docker-filter-1"),
        ),
        ("/HostConfig/IpcMode", json!("host")),
        ("/HostConfig/NetworkMode", json!("host")),
        (
            "/HostConfig/NetworkMode",
            json!("container:kaeso-updater-1"),
        ),
        ("/HostConfig/UTSMode", json!("host")),
        ("/HostConfig/UsernsMode", json!("host")),
        (
            "/HostConfig/Devices",
            json!([{ "PathOnHost": "/dev/sda", "PathInContainer": "/dev/sda", "CgroupPermissions": "rwm" }]),
        ),
        (
            "/HostConfig/DeviceRequests",
            json!([{ "Driver": "nvidia", "Count": -1 }]),
        ),
        ("/HostConfig/DeviceCgroupRules", json!(["b *:* rwm"])),
        ("/HostConfig/SecurityOpt", json!(["seccomp=unconfined"])),
        ("/HostConfig/SecurityOpt", json!(["apparmor=unconfined"])),
        ("/HostConfig/SecurityOpt", json!(["label=disable"])),
        ("/HostConfig/SecurityOpt", json!(["systempaths=unconfined"])),
        ("/HostConfig/MaskedPaths", json!([])),
        ("/HostConfig/ReadonlyPaths", json!(["/proc/bus"])),
        ("/HostConfig/VolumesFrom", json!(["kaeso-docker-filter-1"])),
        ("/HostConfig/Runtime", json!("nvidia")),
        ("/HostConfig/CgroupParent", json!("/")),
        ("/HostConfig/Cgroup", json!("container:kaeso-gateway-1")),
        ("/HostConfig/VolumeDriver", json!("example")),
        (
            "/HostConfig/Annotations",
            json!({ "run.oci.keep_original_groups": "1" }),
        ),
        ("/HostConfig/Resources", json!({ "Privileged": true })),
        ("/HostConfig/Binds", json!(["/:/host"])),
        (
            "/HostConfig/Binds",
            json!(["/var/run/docker.sock:/var/run/docker.sock"]),
        ),
        ("/HostConfig/Binds", json!(["/srv/kaeso/../../etc:/etc:ro"])),
        ("/HostConfig/Binds", json!(["/srv/kaeso-other:/x:ro"])),
        ("/HostConfig/Binds", json!(["/srv/kaeso:/kaeso"])),
        ("/HostConfig/Binds", json!(["/srv/kaeso/data:/data:rw"])),
        (
            "/HostConfig/Mounts",
            json!([{ "Type": "bind", "Source": "/etc", "Target": "/etc", "ReadOnly": true }]),
        ),
        (
            "/HostConfig/Mounts",
            json!([{ "Type": "bind", "Source": "/srv/kaeso", "Target": "/kaeso" }]),
        ),
        (
            "/HostConfig/Mounts",
            json!([{ "Type": "volume", "Target": "/host",
                     "VolumeOptions": { "DriverConfig": { "Name": "local", "Options": { "type": "none", "o": "bind", "device": "/" } } } }]),
        ),
        (
            "/HostConfig/Mounts",
            json!([{ "Type": "npipe", "Source": "x", "Target": "/x" }]),
        ),
        (
            "/HostConfig/Mounts",
            json!([{ "Type": "bind", "Source": "/srv/kaeso", "Target": "/kaeso", "ReadOnly": true,
                     "BindOptions": { "ReadOnlyNonRecursive": true } }]),
        ),
        (
            "/HostConfig/Mounts",
            json!([{ "Type": "volume", "Source": "kaeso_postgres", "Target": "/data",
                     "VolumeOptions": { "Subpath": "../.." } }]),
        ),
        (
            "/HostConfig/Mounts",
            json!([{ "Type": "image", "Source": digest('a'), "Target": "/image",
                     "ImageOptions": { "Subpath": "etc" } }]),
        ),
        ("/Image", json!("alpine:latest")),
        ("/Image", json!("alpine")),
        (
            "/Image",
            json!(format!("ghcr.io/logicplanes/kaeso-other@{}", digest('a'))),
        ),
        (
            "/Image",
            json!(format!(
                "ghcr.io/logicplanes/kaeso-gateway@{}",
                digest('a').to_uppercase()
            )),
        ),
        ("/Privileged", json!(true)),
        ("/Binds", json!(["/:/host"])),
        ("/CapAdd", json!(["SYS_ADMIN"])),
    ];
    for (pointer, value) in wider {
        let mut spec = caddy();
        let mut target = &mut spec;
        for key in pointer.trim_start_matches('/').split('/') {
            target = &mut target[key];
        }
        *target = value.clone();
        let (status, body) = world
            .call(Method::POST, "/v1.44/containers/create", Some(spec))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{pointer} = {value}: {body}");
        let message = body["message"].as_str().unwrap_or_default();
        assert!(
            message.starts_with("the Docker filter refuses this call: "),
            "{message}"
        );
    }
    assert!(world.seen().is_empty(), "Docker saw none of them");
}

#[tokio::test]
async fn a_field_written_twice_or_in_another_case_is_refused() {
    let world = world("ambiguous").await;
    let image = console();
    for body in [
        format!(r#"{{"Image":"{image}","HostConfig":{{"Privileged":false,"privileged":true}}}}"#),
        format!(r#"{{"Image":"{image}","HostConfig":{{"PRIVILEGED":true}}}}"#),
        format!(r#"{{"Image":"{image}","hostconfig":{{"Privileged":true}}}}"#),
        format!(r#"{{"Image":"{image}","HostConfig":{{"Privilеged":true}}}}"#),
        format!(r#"{{"Image":"{image}","HostConfig":{{}},"HostConfig":{{"Privileged":true}}}}"#),
        format!(r#"{{"image":"{image}","Image":"alpine"}}"#),
        format!(r#"{{"Image":"{image}"}} {{"Privileged":true}}"#),
        "[]".to_owned(),
    ] {
        let response = send(
            &world.filter,
            request(
                Method::POST,
                "/v1.44/containers/create",
                full(body.clone()),
                true,
            ),
        )
        .await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{body}");
    }
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn a_container_that_joins_as_the_compose_runner_must_be_the_runner() {
    let world = world("runner").await;
    let mut aliased = caddy();
    aliased["NetworkingConfig"]["EndpointsConfig"]["kaeso_docker"] =
        json!({ "Aliases": ["Updater-Runner"] });
    let (status, _) = world
        .call(Method::POST, "/v1.44/containers/create", Some(aliased))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = world
        .call(
            Method::POST,
            "/v1.44/containers/create?name=updater-runner",
            Some(caddy()),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let mut wide = runner_spec();
    wide["HostConfig"]["Tmpfs"] = json!({ "/tmp": "rw,exec" });
    let (status, body) = world
        .call(Method::POST, "/v1.44/containers/create", Some(wide))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("compose runner's Tmpfs"),
        "{body}"
    );
    for (field, value) in [
        (
            "/Entrypoint",
            json!(["/lib64/ld-linux-x86-64.so.2", "/srv/kaeso/compose.yaml"]),
        ),
        ("/Cmd", json!(["/srv/kaeso/compose.yaml"])),
        ("/HostConfig/CapAdd", json!(["DAC_READ_SEARCH"])),
    ] {
        let mut other = runner_spec();
        let mut target = &mut other;
        for key in field.trim_start_matches('/').split('/') {
            target = &mut target[key];
        }
        *target = value;
        let (status, body) = world
            .call(Method::POST, "/v1.44/containers/create", Some(other))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{field}: {body}");
    }
    let mut elsewhere = runner_spec();
    elsewhere["HostConfig"]["Binds"] = json!(["/etc:/etc:ro"]);
    elsewhere["WorkingDir"] = json!("/etc");
    let (status, _) = world
        .call(Method::POST, "/v1.44/containers/create", Some(elsewhere))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn pulls_networks_volumes_and_calls_an_update_never_makes_are_refused() {
    let world = world("other").await;
    let refused: Vec<(Method, String, Option<Value>)> = vec![
        (
            Method::POST,
            "/v1.44/images/create?fromImage=alpine&tag=latest".into(),
            None,
        ),
        (
            Method::POST,
            "/v1.44/images/create?fromImage=alpine".into(),
            None,
        ),
        (
            Method::POST,
            "/v1.44/images/create?fromImage=alpine%3Alatest".into(),
            None,
        ),
        (
            Method::POST,
            "/v1.44/images/create?fromSrc=-&repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway".into(),
            None,
        ),
        (
            Method::POST,
            format!(
                "/v1.44/images/create?fromImage=ghcr.io%2Flogicplanes%2Fkaeso-other&tag={}",
                digest('a')
            ),
            None,
        ),
        (
            Method::POST,
            format!(
                "/v1.44/images/create?fromImage=alpine&tag={0}&fromImage=busybox&tag={0}",
                digest('a')
            ),
            None,
        ),
        (
            Method::POST,
            "/v1.44/networks/create".into(),
            Some(json!({ "Name": "lan", "Driver": "macvlan", "Options": { "parent": "eth0" } })),
        ),
        (
            Method::POST,
            "/v1.44/networks/create".into(),
            Some(json!({ "Name": "lan", "ConfigFrom": { "Network": "lan-config" } })),
        ),
        (
            Method::POST,
            "/v1.44/volumes/create".into(),
            Some(
                json!({ "Name": "host", "DriverOpts": { "type": "none", "o": "bind", "device": "/srv/kaeso" } }),
            ),
        ),
        (
            Method::POST,
            "/v1.44/volumes/create".into(),
            Some(json!({ "Name": "x", "Driver": "example" })),
        ),
        (
            Method::POST,
            format!("/v1.44/containers/{HEX}/exec"),
            Some(json!({ "Cmd": ["sh"] })),
        ),
        (Method::POST, format!("/v1.44/containers/{HEX}/kill"), None),
        (
            Method::POST,
            format!("/v1.44/containers/{HEX}/update"),
            Some(json!({ "Memory": 0 })),
        ),
        (Method::POST, "/v1.44/build".into(), None),
        (
            Method::POST,
            "/v1.44/services/create".into(),
            Some(json!({})),
        ),
        (Method::DELETE, "/v1.44/volumes/kaeso_postgres".into(), None),
        (
            Method::POST,
            format!("/v1.44/containers/{HEX}/start"),
            Some(json!({ "Privileged": true })),
        ),
        (
            Method::GET,
            format!("/v1.44/containers/{HEX}/archive?path=%2Fetc"),
            None,
        ),
        (Method::GET, format!("/v1.44/containers/{HEX}/export"), None),
        (Method::GET, "/v1.44/images/get?names=x".into(), None),
        (Method::GET, "/v1.44/swarm/unlockkey".into(), None),
        (Method::GET, "/v1.44/events".into(), None),
    ];
    for (method, path, body) in refused {
        let (status, answer) = world.call(method.clone(), &path, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}: {answer}");
    }
    let form = request(
        Method::POST,
        &format!(
            "/v1.44/images/create?fromImage=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag={}",
            digest('d')
        ),
        full("fromImage=alpine&tag=latest"),
        false,
    );
    assert_eq!(
        send(&world.filter, form).await.status(),
        StatusCode::FORBIDDEN
    );
    let mut upgrade = request(
        Method::POST,
        &format!("/v1.44/containers/{HEX}/stop"),
        full(""),
        false,
    );
    upgrade
        .headers_mut()
        .insert("upgrade", "tcp".parse().unwrap());
    upgrade
        .headers_mut()
        .insert("connection", "Upgrade".parse().unwrap());
    assert_eq!(
        send(&world.filter, upgrade).await.status(),
        StatusCode::FORBIDDEN
    );
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn only_containers_the_filter_could_have_created_are_started_or_given_files() {
    let world = world("foreign").await;
    for id in [FOREIGN, BEHIND] {
        let (status, body) = world
            .call(Method::POST, &format!("/v1.44/containers/{id}/start"), None)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        let copy = request(
            Method::PUT,
            &format!("/v1.44/containers/{id}/archive?path=%2F"),
            full("tar"),
            false,
        );
        assert_eq!(
            send(&world.filter, copy).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    assert!(world.seen().is_empty());

    let (status, body) = world
        .call(
            Method::POST,
            "/v1.44/containers/kaeso-gateway-1/start",
            None,
        )
        .await;
    assert!(status.is_success(), "{body}");
    assert_eq!(
        world.seen()[0].path,
        format!("/v1.44/containers/{STOPPED}/start"),
        "the start goes to the container that was checked, not to a name"
    );
}

#[tokio::test]
async fn a_new_container_may_not_mount_the_filters_socket_or_a_volume_that_binds_the_host() {
    let world = world("volumes").await;
    for (what, host) in [
        (
            "the filter's socket",
            json!({ "Mounts": [volume("kaeso_docker_filter", "/run/docker-filter")] }),
        ),
        (
            "the filter's socket as a bind",
            json!({ "Binds": ["kaeso_docker_filter:/run/docker-filter"] }),
        ),
        (
            "a local volume that binds /",
            json!({ "Binds": ["kaeso_host_root:/host"] }),
        ),
        (
            "another stack's volume",
            json!({ "Mounts": [volume("portainer_data", "/data")] }),
        ),
    ] {
        let mut spec = compose_service(&console(), host);
        spec["HostConfig"]["NetworkMode"] = json!("kaeso_edge");
        let (status, body) = world
            .call(Method::POST, "/v1.44/containers/create", Some(spec))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what}: {body}");
        assert!(
            body["message"].as_str().unwrap().contains("volume"),
            "{what}: {body}"
        );
    }
    let fresh = compose_service(
        &console(),
        json!({ "NetworkMode": "kaeso_edge", "Mounts": [volume("kaeso_new", "/data")] }),
    );
    let (status, body) = world
        .call(Method::POST, "/v1.44/containers/create", Some(fresh))
        .await;
    assert!(
        status.is_success(),
        "a volume Docker creates on the way: {body}"
    );
}

#[tokio::test]
async fn a_new_container_joins_only_the_install_s_own_networks() {
    let world = world("networks").await;
    for (what, mode, endpoints) in [
        ("another stack's network", "traefik_internal", json!({})),
        (
            "another stack's network beside its own",
            "kaeso_edge",
            json!({ "traefik_internal": {} }),
        ),
        ("Docker's default bridge", "bridge", json!({})),
        ("no network named", "", json!({})),
    ] {
        let mut spec = compose_service(&console(), json!({ "NetworkMode": mode }));
        spec["NetworkingConfig"]["EndpointsConfig"] = endpoints;
        let (status, body) = world
            .call(Method::POST, "/v1.44/containers/create", Some(spec))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what}: {body}");
        assert!(
            body["message"].as_str().unwrap().contains("network"),
            "{what}: {body}"
        );
    }
    assert!(world.seen().is_empty());
}

// What Docker Compose 5.6 sends for a console that also joins a network made by hand.
fn console_on_proxy(aliases: &[&str], set: Value) -> Value {
    let mut spec = compose_service(&console(), json!({ "NetworkMode": "kaeso_edge" }));
    let mut endpoint = json!({
        "IPAMConfig": {}, "Links": null, "Aliases": aliases, "DriverOpts": null, "GwPriority": 0,
        "NetworkID": "", "EndpointID": "", "Gateway": "", "IPAddress": "", "MacAddress": "",
        "IPPrefixLen": 0, "IPv6Gateway": "", "GlobalIPv6Address": "", "GlobalIPv6PrefixLen": 0,
        "DNSNames": null
    });
    for (field, value) in set.as_object().unwrap() {
        endpoint[field] = value.clone();
    }
    spec["NetworkingConfig"]["EndpointsConfig"]["kaeso-proxy"] = endpoint;
    spec
}

#[tokio::test]
async fn a_new_container_joins_a_network_made_by_hand_only_beside_the_install_and_by_its_names() {
    let world = world("shared").await;
    let replacement = "0123456789ab_kaeso-console-1";
    let names = ["kaeso-console-1", "console", "kaeso-console"];
    for (what, name, spec) in [
        (
            "Compose's replacement",
            replacement,
            console_on_proxy(&names, json!({})),
        ),
        (
            "a new replica",
            "kaeso-console-2",
            console_on_proxy(&["kaeso-console-2", "console", "kaeso-console"], json!({})),
        ),
        (
            "the updater's clone, at the address the console has there",
            "kaeso-console-1",
            console_on_proxy(
                &names,
                json!({ "IPAMConfig": { "IPv4Address": PROXY_ADDRESS } }),
            ),
        ),
    ] {
        let (status, body) = world
            .call(
                Method::POST,
                &format!("/v1.54/containers/create?name={name}"),
                Some(spec),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{what}: {body}");
    }
    assert_eq!(world.seen().len(), 3);

    for (what, name, spec) in [
        (
            "another stack's name",
            Some("nextcloud"),
            console_on_proxy(&[], json!({})),
        ),
        (
            "a name Docker chooses",
            None,
            console_on_proxy(&[], json!({})),
        ),
        (
            "another stack's alias, which only its container there has",
            Some(replacement),
            console_on_proxy(&["kaeso-console-1", "nextcloud"], json!({})),
        ),
        (
            "another address",
            Some(replacement),
            console_on_proxy(
                &names,
                json!({ "IPAMConfig": { "IPv4Address": "198.51.100.8" } }),
            ),
        ),
        (
            "a MAC address",
            Some(replacement),
            console_on_proxy(&names, json!({ "MacAddress": "02:42:c6:33:64:09" })),
        ),
        (
            "driver options",
            Some(replacement),
            console_on_proxy(
                &names,
                json!({ "DriverOpts": { "com.example.option": "1" } }),
            ),
        ),
        (
            "links",
            Some(replacement),
            console_on_proxy(&names, json!({ "Links": ["nextcloud:db"] })),
        ),
    ] {
        let path = name.map_or("/v1.54/containers/create".to_owned(), |n| {
            format!("/v1.54/containers/create?name={n}")
        });
        let (status, body) = world.call(Method::POST, &path, Some(spec)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what}: {body}");
        assert!(
            body["message"].as_str().unwrap().contains("`kaeso-proxy`"),
            "{what}: {body}"
        );
    }

    let mut lan = compose_service(&console(), json!({ "NetworkMode": "lan" }));
    lan["NetworkingConfig"]["EndpointsConfig"] = json!({ "lan": {} });
    let (status, body) = world
        .call(
            Method::POST,
            "/v1.54/containers/create?name=kaeso-console-1",
            Some(lan),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(
        body["message"].as_str().unwrap().contains("network `lan`"),
        "a network no container of the install joins: {body}"
    );
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn calls_act_only_on_the_install_s_containers_and_its_runners() {
    let world = world("own").await;
    for id in [FOREIGN, STRAY] {
        for (method, path) in [
            (Method::GET, format!("/v1.44/containers/{id}/json")),
            (
                Method::GET,
                format!("/v1.44/containers/{id}/logs?stdout=true"),
            ),
            (Method::POST, format!("/v1.44/containers/{id}/stop?t=10")),
            (
                Method::POST,
                format!("/v1.44/containers/{id}/rename?name=kaeso-gateway-9"),
            ),
            (Method::DELETE, format!("/v1.44/containers/{id}?force=true")),
            (Method::POST, format!("/v1.44/containers/{id}/start")),
        ] {
            let (status, body) = world.call(method.clone(), &path, None).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}: {body}");
            assert!(
                body["message"]
                    .as_str()
                    .unwrap()
                    .contains("not one of the install's"),
                "{method} {path}: {body}"
            );
        }
    }
    assert!(world.seen().is_empty());

    for (method, path) in [
        (Method::GET, format!("/v1.44/containers/{RUNNER}/json")),
        (
            Method::DELETE,
            format!("/v1.44/containers/{RUNNER}?force=true"),
        ),
        (
            Method::GET,
            "/v1.44/containers/kaeso-gateway-1/json".to_owned(),
        ),
    ] {
        let (status, body) = world.call(method.clone(), &path, None).await;
        assert!(status.is_success(), "{method} {path}: {body}");
    }
    let seen: Vec<String> = world.seen().into_iter().map(|s| s.path).collect();
    assert_eq!(
        seen,
        [
            format!("/v1.44/containers/{RUNNER}/json"),
            format!("/v1.44/containers/{RUNNER}?force=true"),
            format!("/v1.44/containers/{STOPPED}/json"),
        ],
        "each call goes to the container that was checked, not to a name"
    );
}

#[tokio::test]
async fn a_container_on_a_network_made_by_hand_keeps_a_name_of_the_install_s() {
    let world = world("rename").await;
    let (status, body) = world
        .call(
            Method::POST,
            &format!("/v1.44/containers/{HOLDER}/rename?name=nextcloud"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(
        body["message"].as_str().unwrap().contains("`kaeso-proxy`"),
        "{body}"
    );
    assert!(world.seen().is_empty());
    for (id, name) in [
        (HOLDER, "kaeso-console-1-previous"),
        (STOPPED, "a-name-only-the-install-s-networks-know"),
    ] {
        let (status, body) = world
            .call(
                Method::POST,
                &format!("/v1.44/containers/{id}/rename?name={name}"),
                None,
            )
            .await;
        assert!(status.is_success(), "{id} {name}: {body}");
    }
    assert_eq!(world.seen().len(), 2);
}

#[tokio::test]
async fn a_new_network_takes_no_range_but_the_edge_network_s_and_no_driver_options() {
    let world = world("network-ranges").await;
    let edge = |ipam: Value| json!({ "Name": "kaeso_extra", "Driver": "bridge", "IPAM": ipam });
    for (what, spec) in [
        (
            "the host's own range",
            edge(json!({ "Config": [{ "Subnet": "10.0.0.0/24" }] })),
        ),
        (
            "a narrower range inside the host's",
            edge(json!({ "Config": [{ "Subnet": "10.0.0.52/30" }] })),
        ),
        (
            "the edge range beside another",
            edge(json!({ "Config": [{ "Subnet": EDGE_SUBNET }, { "Subnet": "0.0.0.0/1" }] })),
        ),
        (
            "an IPv6 range",
            edge(json!({ "Config": [{ "Subnet": "fd00::/64" }] })),
        ),
        (
            "a gateway of its own",
            edge(json!({ "Config": [{ "Subnet": EDGE_SUBNET, "Gateway": "192.0.2.53" }] })),
        ),
        (
            "an address range of its own",
            edge(json!({ "Config": [{ "Subnet": EDGE_SUBNET, "IPRange": "192.0.2.0/28" }] })),
        ),
        (
            "reserved addresses",
            edge(
                json!({ "Config": [{ "Subnet": EDGE_SUBNET, "AuxiliaryAddresses": { "dns": "192.0.2.53" } }] }),
            ),
        ),
        (
            "another address manager",
            edge(json!({ "Driver": "example", "Config": [] })),
        ),
        (
            "address manager options",
            edge(json!({ "Options": { "example": "1" } })),
        ),
        (
            "the host's bridge",
            json!({ "Name": "kaeso_extra", "Options": { "com.docker.network.bridge.name": "docker0" } }),
        ),
        (
            "routed without address translation",
            json!({ "Name": "kaeso_extra", "Options": { "com.docker.network.bridge.gateway_mode_ipv4": "routed" } }),
        ),
        (
            "a field Docker may add later",
            json!({ "Name": "kaeso_extra", "Example": { "Host": true } }),
        ),
    ] {
        let (status, body) = world
            .call(Method::POST, "/v1.44/networks/create", Some(spec))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what}: {body}");
        assert!(
            body["message"].as_str().unwrap().contains("network's"),
            "{what}: {body}"
        );
    }
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn an_image_is_tagged_only_as_the_kaeso_image_it_was_pulled_as() {
    let world = world("tags").await;
    let gateway = format!("ghcr.io/logicplanes/kaeso-gateway@{}", digest('d'));
    for (what, source, query) in [
        (
            "an image under another Kaeso name",
            gateway.clone(),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-console&tag=3.4.6".to_owned(),
        ),
        (
            "an image under a third party's name",
            gateway.clone(),
            "repo=postgres&tag=18.7-alpine".to_owned(),
        ),
        (
            "a third party's image under a Kaeso name",
            format!("docker.io/library/alpine@{}", digest('a')),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag=3.4.6".to_owned(),
        ),
        (
            "an image named by tag",
            "ghcr.io/logicplanes/kaeso-gateway:1.2.3".to_owned(),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag=3.4.6".to_owned(),
        ),
        (
            "an image named by id",
            digest('d'),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag=3.4.6".to_owned(),
        ),
        (
            "a tag that is no tag",
            gateway.clone(),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag=a%2Fb".to_owned(),
        ),
        (
            "no tag",
            gateway.clone(),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway".to_owned(),
        ),
        (
            "two repositories",
            gateway.clone(),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway&repo=postgres&tag=3.4.6".to_owned(),
        ),
        (
            "a setting the updater never sends",
            gateway.clone(),
            "repo=ghcr.io%2Flogicplanes%2Fkaeso-gateway&tag=3.4.6&force=1".to_owned(),
        ),
    ] {
        let (status, body) = world
            .call(
                Method::POST,
                &format!("/v1.44/images/{source}/tag?{query}"),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what}: {body}");
    }
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn a_container_docker_no_longer_has_is_not_found_rather_than_refused() {
    let world = world("gone").await;
    let (status, body) = world
        .call(
            Method::POST,
            &format!("/v1.44/containers/{GONE}/start"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["message"], format!("No such container: {GONE}"));
    let copy = request(
        Method::PUT,
        &format!("/v1.44/containers/{GONE}/archive?path=%2F"),
        full("tar"),
        false,
    );
    assert_eq!(
        send(&world.filter, copy).await.status(),
        StatusCode::NOT_FOUND
    );
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn files_are_copied_only_into_a_container_that_is_not_running_and_stream_through() {
    let world = world("archive").await;
    let (tx, rx) = mpsc::unbounded_channel::<Chunk>();
    let chunked = StreamBody::new(futures::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|c| (c, rx))
    }))
    .boxed();
    tx.send(Ok(Frame::data(Bytes::from_static(b"first part of a tar "))))
        .unwrap();
    tx.send(Ok(Frame::data(Bytes::from_static(b"second part"))))
        .unwrap();
    drop(tx);
    let copy = request(
        Method::PUT,
        &format!("/v1.44/containers/{STOPPED}/archive?path=%2F"),
        chunked,
        false,
    );
    let response = send(&world.filter, copy).await;
    assert_eq!(response.status(), StatusCode::OK);
    let seen = world.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].path,
        format!("/v1.44/containers/{STOPPED}/archive?path=%2F")
    );
    assert_eq!(&seen[0].body[..], b"first part of a tar second part");

    let into_running = request(
        Method::PUT,
        &format!("/v1.44/containers/{RUNNING}/archive?path=%2F"),
        full("tar"),
        false,
    );
    let response = send(&world.filter, into_running).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&body).contains("not running"));
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn a_log_reaches_the_caller_as_docker_writes_it() {
    let world = world("logs").await;
    let (tx, rx) = mpsc::unbounded_channel();
    *world.docker.logs.lock().unwrap() = Some(rx);
    let chunks: Chunks = tx;
    let response = send(
        &world.filter,
        request(
            Method::GET,
            &format!("/v1.44/containers/{HEX}/logs?stdout=true"),
            full(""),
            false,
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    let mut next = async || body.frame().await.map(|f| f.unwrap().into_data().unwrap());
    chunks
        .send(Ok(Frame::data(Bytes::from_static(b"pulling\n"))))
        .unwrap();
    assert_eq!(next().await, Some(Bytes::from_static(b"pulling\n")));
    chunks
        .send(Ok(Frame::data(Bytes::from_static(b"done\n"))))
        .unwrap();
    assert_eq!(next().await, Some(Bytes::from_static(b"done\n")));
    drop(chunks);
    assert_eq!(next().await, None);
}

#[tokio::test]
async fn the_healthcheck_passes_only_while_the_filter_reaches_docker() {
    let world = world("health").await;
    assert!(docker_filter::healthy(&world.filter).await);
    assert!(!docker_filter::healthy(&world.dir.join("missing.sock")).await);
    let alone = world.dir.join("alone.sock");
    let without_docker =
        Arc::new(Filter::new(world.dir.join("no-docker.sock"), Some(DIR)).unwrap());
    tokio::spawn(without_docker.serve(
        docker_filter::listen(&alone).unwrap(),
        std::future::pending(),
    ));
    assert!(!docker_filter::healthy(&alone).await);
}
